//! The board's server: a small HTTP/1.1 server on `127.0.0.1`, one thread per connection (at most
//! [`CONNECTIONS`]), serving one embedded page and its script and style, the board as JSON, and actions.
//!
//! Why a page on loopback can't be used against its person:
//!
//! - **Where it listens.** `127.0.0.1` only; no address is configurable.
//! - **Who it answers.** Every request's `Host` must be this server's own (`127.0.0.1:<port>` or
//!   `localhost:<port>`), so a site that rebinds its own name to 127.0.0.1 gets nothing. An API request
//!   another site's page sends is refused by its `Sec-Fetch-Site`, or its `Origin` where a browser sends
//!   no `Sec-Fetch-Site`.
//! - **Reads** need no token: they show what `ratchet board data` shows anyone on this machine, and
//!   composing signs nothing (the core is read-only while it composes).
//! - **Actions** are POSTs that must carry the token of this run (random, kept in a 0600 file and put in
//!   the page), the header `X-Ratchet-Board: 1`, a JSON body and an `Origin` that is the board's own. A
//!   form on another site can set none of the headers, and a script there can't read the page to learn
//!   the token; a preflight is never answered.
//! - **What an action runs**: only an action a panel of the board as now composed declares, with the
//!   values one of its rows offers and typed values that fit their declared shapes ([`super::panel`]),
//!   run as `ratchet <command>` with the daemon's own identity, so every rule and refusal of the core
//!   holds. Each is logged, with what it ran and how it ended.
//! - **Framing.** `frame-ancestors 'none'` unless the team names sources, and a policy that loads
//!   scripts and styles only from the board itself, and nothing else from anywhere.

use super::panel;
use client::{Error, Result, hex, hmac};
use serde_json::{Map, Value as Json, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The page, its script and its style, embedded: nothing is fetched from anywhere else.
pub const PAGE: &str = include_str!("page/board.html");
/// The page's script.
pub const SCRIPT: &str = include_str!("page/board.js");
/// The page's style.
pub const STYLE: &str = include_str!("page/board.css");
/// The page's icon.
pub const ICON: &str = include_str!("page/icon.svg");
/// The paths the page may load, each one embedded.
pub const ASSETS: &[&str] = &["/board.js", "/board.css", "/icon.svg"];

/// Connections served at once.
pub const CONNECTIONS: usize = 16;
const HEADERS_LIMIT: usize = 16 * 1024;
const BODY_LIMIT: usize = 64 * 1024;
const READ_FOR: Duration = Duration::from_secs(5);
/// The header every action carries, beside the token's.
pub const HEADER: &str = "x-ratchet-board";
/// The token's header.
pub const TOKEN_HEADER: &str = "x-ratchet-token";

/// Runs `ratchet <args>` as the person whose board it is: its output, or what it said when it failed.
pub trait Runner: Send + Sync {
    /// One command.
    fn run(&self, args: &[String]) -> std::result::Result<String, String>;
}

/// How the server runs.
pub struct Options {
    /// On `127.0.0.1`; 0 for any free port.
    pub port: u16,
    /// The least time between two compositions.
    pub refresh: Duration,
    /// Whether actions run.
    pub actions: bool,
    /// CSP sources that may frame the page; none by default.
    pub frame_ancestors: Vec<String>,
    /// Where this run's token is kept, at mode 0600.
    pub token_file: PathBuf,
    /// Where each action is logged, a JSON line each.
    pub log_file: PathBuf,
}

struct Shared {
    opts: Options,
    port: u16,
    token: String,
    runner: Arc<dyn Runner>,
    board: Mutex<Option<(Instant, Json)>>,
    acting: Mutex<()>,
    busy: AtomicUsize,
}

/// A running server.
pub struct Server {
    url: String,
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    /// Binds `127.0.0.1:<port>`, writes this run's token, and serves until stopped.
    pub fn start(opts: Options, runner: Arc<dyn Runner>) -> Result<Server> {
        let listener = TcpListener::bind(("127.0.0.1", opts.port)).map_err(|e| {
            Error::new(format!(
                "the board can't listen on 127.0.0.1:{}: {e} ([serve.board] port)",
                opts.port
            ))
        })?;
        let addr = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        let token = new_token()?;
        write_token(&opts.token_file, &token)?;
        let shared = Arc::new(Shared {
            port: addr.port(),
            opts,
            token,
            runner,
            board: Mutex::new(None),
            acting: Mutex::new(()),
            busy: AtomicUsize::new(0),
        });
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::Builder::new()
            .name("ratchet-board".into())
            .spawn(move || accept(&listener, &shared, &flag))?;
        Ok(Server {
            url: format!("http://127.0.0.1:{}/", addr.port()),
            addr,
            stop,
            thread: Some(thread),
        })
    }

    /// Where it serves: `http://127.0.0.1:<port>/`.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Its address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Stops it, and waits for its listener to close.
    pub fn stop(mut self) {
        self.halt();
    }

    fn halt(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.halt();
    }
}

fn new_token() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| Error::new(format!("no randomness: {e}")))?;
    Ok(hex::encode(&b))
}

/// Writes the token where only this user can read it: made anew at mode 0600 each run.
fn write_token(path: &std::path::Path, token: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let _ = std::fs::remove_file(path);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(path)?;
    f.write_all(format!("{token}\n").as_bytes())?;
    Ok(())
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                if shared.busy.fetch_add(1, Ordering::SeqCst) >= CONNECTIONS {
                    shared.busy.fetch_sub(1, Ordering::SeqCst);
                    let mut stream = stream;
                    reply(
                        &mut stream,
                        &shared.opts,
                        503,
                        "application/json",
                        br#"{"error":"busy"}"#,
                    );
                    continue;
                }
                let s = shared.clone();
                let spawned = std::thread::Builder::new()
                    .name("ratchet-board-conn".into())
                    .spawn(move || {
                        let mut stream = stream;
                        handle(&mut stream, &s);
                        s.busy.fetch_sub(1, Ordering::SeqCst);
                    });
                if spawned.is_err() {
                    shared.busy.fetch_sub(1, Ordering::SeqCst);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(25)),
        }
    }
}

/// A request: its method, path, query, headers (lowercased names) and body.
#[derive(Debug, Default)]
pub struct Request {
    /// `GET`, `POST`, ...
    pub method: String,
    /// The path, without the query.
    pub path: String,
    /// The query, without `?`.
    pub query: String,
    /// Header names lowercased, with their values.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Request {
    /// A header's value, by its lowercased name.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn param(&self, name: &str) -> Option<String> {
        self.query.split('&').find_map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (k == name).then(|| unescape(v))
        })
    }
}

/// `%xx` and `+` in a query value.
fn unescape(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b.get(i) {
            Some(b'+') => out.push(b' '),
            Some(b'%') => match b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(x) => {
                    out.push(x);
                    i += 2;
                }
                None => out.push(b'%'),
            },
            Some(c) => out.push(*c),
            None => {}
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn read_request(stream: &mut TcpStream) -> std::result::Result<Option<Request>, String> {
    let _ = stream.set_read_timeout(Some(READ_FOR));
    // Read through the connection itself, never a clone: on Windows a clone is a second socket handle, and
    // closing one of two handles can end the connection with a reset in place of its end, after the reply.
    let mut reader = BufReader::new(&*stream);
    let mut line = String::new();
    let mut taken = 0usize;
    if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
        return Ok(None);
    }
    taken += line.len();
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    let (path, query) = target
        .split_once('?')
        .map_or((target.clone(), String::new()), |(p, q)| {
            (p.to_string(), q.to_string())
        });
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).map_err(|e| e.to_string())? == 0 {
            break;
        }
        taken += h.len();
        if taken > HEADERS_LIMIT {
            return Err("headers too large".into());
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let mut req = Request {
        method,
        path,
        query,
        headers,
        body: Vec::new(),
    };
    if req.header("transfer-encoding").is_some() {
        return Err("no transfer encodings".into());
    }
    let length: usize = match req.header("content-length") {
        Some(v) => v.parse().map_err(|_| "bad content-length".to_string())?,
        None => 0,
    };
    if length > BODY_LIMIT {
        return Err("body too large".into());
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body).map_err(|e| e.to_string())?;
    req.body = body;
    Ok(Some(req))
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        421 => "Misdirected Request",
        422 => "Unprocessable Entity",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

/// The page's policy: everything from nowhere but the board itself, and framed by nothing unless the
/// team says.
pub fn policy(frame_ancestors: &[String]) -> String {
    let frames = if frame_ancestors.is_empty() {
        "'none'".to_string()
    } else {
        frame_ancestors.join(" ")
    };
    format!(
        "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; \
         base-uri 'none'; form-action 'none'; frame-ancestors {frames}"
    )
}

fn reply(stream: &mut TcpStream, opts: &Options, status: u16, kind: &str, body: &[u8]) {
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Content-Security-Policy: {}\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Cross-Origin-Resource-Policy: same-origin\r\nConnection: close\r\n",
        reason(status),
        body.len(),
        policy(&opts.frame_ancestors)
    );
    if opts.frame_ancestors.is_empty() {
        head.push_str("X-Frame-Options: DENY\r\n");
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn error(stream: &mut TcpStream, opts: &Options, status: u16, why: &str) {
    reply(
        stream,
        opts,
        status,
        "application/json",
        json!({ "error": why }).to_string().as_bytes(),
    );
}

/// Why a request isn't answered, if it isn't: a `Host` that isn't this server's, or an API request from
/// another site's page.
pub fn refused(req: &Request, port: u16) -> Option<(u16, &'static str)> {
    let own_hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    if !req
        .header("host")
        .is_some_and(|h| own_hosts.iter().any(|o| o == h))
    {
        return Some((
            421,
            "unexpected Host: the board answers only at its own address",
        ));
    }
    if req.path.starts_with("/api/") {
        if let Some(site) = req.header("sec-fetch-site")
            && site != "same-origin"
            && site != "none"
        {
            return Some((403, "a cross-site request"));
        }
        if let Some(o) = req.header("origin")
            && !own_origin(o, port)
        {
            return Some((403, "a cross-origin request"));
        }
    }
    None
}

fn own_origin(origin: &str, port: u16) -> bool {
    origin == format!("http://127.0.0.1:{port}") || origin == format!("http://localhost:{port}")
}

/// Why an action's POST isn't run, if it isn't: its origin, its header, its token, its body's type.
pub fn refused_action(req: &Request, port: u16, token: &str) -> Option<&'static str> {
    if !req.header("origin").is_some_and(|o| own_origin(o, port)) {
        return Some(
            "an action comes from the board's own page: its Origin is missing or another's",
        );
    }
    if req.header(HEADER) != Some("1") {
        return Some("an action carries X-Ratchet-Board: 1");
    }
    let given = req.header(TOKEN_HEADER).unwrap_or("");
    if !hmac::equal(given.as_bytes(), token.as_bytes()) {
        return Some("an action carries this run's token, which the board's page holds");
    }
    if !req
        .header("content-type")
        .is_some_and(|c| c.split(';').next().map(str::trim) == Some("application/json"))
    {
        return Some("an action's body is JSON");
    }
    None
}

/// The page, with this run's token in it.
pub fn page(token: &str) -> String {
    PAGE.replace("__RATCHET_TOKEN__", token)
}

fn handle(stream: &mut TcpStream, s: &Shared) {
    let req = match read_request(stream) {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(e) => return error(stream, &s.opts, 400, &e),
    };
    if let Some((status, why)) = refused(&req, s.port) {
        return error(stream, &s.opts, status, why);
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => reply(
            stream,
            &s.opts,
            200,
            "text/html; charset=utf-8",
            page(&s.token).as_bytes(),
        ),
        ("GET", "/board.js") => reply(
            stream,
            &s.opts,
            200,
            "text/javascript; charset=utf-8",
            SCRIPT.as_bytes(),
        ),
        ("GET", "/board.css") => reply(
            stream,
            &s.opts,
            200,
            "text/css; charset=utf-8",
            STYLE.as_bytes(),
        ),
        ("GET", "/icon.svg" | "/favicon.ico") => {
            reply(stream, &s.opts, 200, "image/svg+xml", ICON.as_bytes());
        }
        ("GET", "/api/board") => match board(s) {
            Ok(b) => {
                let who = match req.param("who").as_deref() {
                    Some("me") => b
                        .pointer("/viewer/seat")
                        .and_then(Json::as_str)
                        .map(str::to_string),
                    Some("") | None => None,
                    Some(w) => Some(w.to_string()),
                };
                let out = panel::filter(&b, who.as_deref());
                reply(
                    stream,
                    &s.opts,
                    200,
                    "application/json",
                    out.to_string().as_bytes(),
                );
            }
            Err(e) => error(stream, &s.opts, 500, &e.0),
        },
        ("POST", "/api/action") => {
            if let Some(why) = refused_action(&req, s.port, &s.token) {
                return error(stream, &s.opts, 403, why);
            }
            if !s.opts.actions {
                return error(
                    stream,
                    &s.opts,
                    403,
                    "actions are off ([serve.board] actions)",
                );
            }
            match act(s, &req.body) {
                Ok(out) => reply(
                    stream,
                    &s.opts,
                    200,
                    "application/json",
                    out.to_string().as_bytes(),
                ),
                Err((status, why)) => error(stream, &s.opts, status, &why),
            }
        }
        (_, "/api/action") => error(stream, &s.opts, 405, "actions are POSTs"),
        _ => error(stream, &s.opts, 404, "not found"),
    }
}

/// The board, composed at most once a refresh however many pages ask.
fn board(s: &Shared) -> Result<Json> {
    let mut kept = s.board.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, b)) = kept.as_ref()
        && at.elapsed() < s.opts.refresh
    {
        return Ok(b.clone());
    }
    let out = s
        .runner
        .run(&["board".into(), "data".into(), "--json".into()])
        .map_err(Error::new)?;
    let b: Json = out
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('{'))
        .and_then(|l| serde_json::from_str(l).ok())
        .ok_or_else(|| Error::new("`ratchet board data` answered something else"))?;
    *kept = Some((Instant::now(), b.clone()));
    Ok(b)
}

fn act(s: &Shared, body: &[u8]) -> std::result::Result<Json, (u16, String)> {
    let req: Json = serde_json::from_slice(body).map_err(|e| (400, format!("not JSON: {e}")))?;
    let panel_id = req.get("panel").and_then(Json::as_str).unwrap_or("");
    let action = req.get("action").and_then(Json::as_str).unwrap_or("");
    let values: Map<String, Json> = req
        .get("values")
        .and_then(Json::as_object)
        .cloned()
        .unwrap_or_default();
    let b = board(s).map_err(|e| (500, e.0))?;
    let p = b
        .get("panels")
        .and_then(Json::as_array)
        .and_then(|a| {
            a.iter()
                .find(|p| p.get("id").and_then(Json::as_str) == Some(panel_id))
        })
        .ok_or_else(|| (422, format!("the board has no panel `{panel_id}`")))?;
    let argv = panel::resolve(p, action, &values).map_err(|e| (422, e.0))?;
    let _one = s.acting.lock().unwrap_or_else(PoisonError::into_inner);
    let ran = s.runner.run(&argv);
    let (ok, output) = match &ran {
        Ok(o) => (true, o.clone()),
        Err(e) => (false, e.clone()),
    };
    log(&s.opts.log_file, panel_id, action, &argv, ok, &output);
    // What the action changed shows at once.
    *s.board.lock().unwrap_or_else(PoisonError::into_inner) = None;
    let tail: String = {
        let lines: Vec<&str> = output.lines().collect();
        lines
            .get(lines.len().saturating_sub(20)..)
            .unwrap_or_default()
            .join("\n")
    };
    Ok(json!({ "ok": ok, "ran": argv, "output": tail }))
}

fn log(path: &std::path::Path, panel: &str, action: &str, argv: &[String], ok: bool, output: &str) {
    let line = json!({
        "time": crate::serve::now_ms(), "panel": panel, "action": action, "ran": argv, "ok": ok,
        "output": output.lines().last().unwrap_or(""),
    });
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
mod tests {
    use super::*;

    /// Every `src` and `href` the page names, and what its script asks for.
    fn referenced(text: &str, attr: &str) -> Vec<String> {
        let mut out = Vec::new();
        let needle = format!("{attr}=\"");
        let mut rest = text;
        while let Some(at) = rest.find(&needle) {
            let after = &rest[at + needle.len()..];
            let end = after.find('"').unwrap();
            out.push(after[..end].to_string());
            rest = &after[end..];
        }
        out
    }

    #[test]
    fn the_page_loads_only_what_is_embedded() {
        let mut refs = referenced(PAGE, "src");
        refs.extend(referenced(PAGE, "href"));
        assert!(!refs.is_empty());
        for r in &refs {
            assert!(
                ASSETS.contains(&r.as_str()),
                "the page names `{r}`, which isn't embedded"
            );
        }
        for (name, text) in [("page", PAGE), ("script", SCRIPT), ("style", STYLE)] {
            for bad in ["http://", "https://", "//cdn", "@import", "url("] {
                assert!(!text.contains(bad), "the {name} holds `{bad}`");
            }
        }
        for bad in [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "document.write",
            "eval(",
            "new Function",
            "import(",
            "XMLHttpRequest",
            "WebSocket",
            "EventSource",
            "<script>",
        ] {
            assert!(!SCRIPT.contains(bad), "the script holds `{bad}`");
            assert!(!PAGE.contains(bad), "the page holds `{bad}`");
        }
        // No inline script, style or handler: the policy allows only the embedded files.
        for bad in [
            "<style",
            " style=",
            " onclick=",
            " onload=",
            " onerror=",
            "javascript:",
        ] {
            assert!(!PAGE.contains(bad), "the page holds `{bad}`");
        }
        let fetches: Vec<&str> = SCRIPT
            .match_indices("fetch(")
            .map(|(i, _)| &SCRIPT[i..i + 20])
            .collect();
        assert!(!fetches.is_empty());
        for f in fetches {
            assert!(
                f.starts_with("fetch(\"/api/") || f.starts_with("fetch(url"),
                "{f}"
            );
        }
        assert!(page("abc").contains("content=\"abc\""));
        assert!(policy(&[]).contains("default-src 'none'"));
        assert!(policy(&[]).contains("frame-ancestors 'none'"));
    }

    fn req(headers: &[(&str, &str)], path: &str) -> Request {
        Request {
            method: "POST".into(),
            path: path.into(),
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..Request::default()
        }
    }

    #[test]
    fn requests_from_elsewhere_are_refused() {
        let own = ("host", "127.0.0.1:9");
        assert!(refused(&req(&[own], "/api/board"), 9).is_none());
        assert!(
            refused(&req(&[("host", "evil.example:9")], "/"), 9).is_some(),
            "rebinding"
        );
        assert!(
            refused(
                &req(&[own, ("sec-fetch-site", "cross-site")], "/api/board"),
                9
            )
            .is_some()
        );
        assert!(
            refused(
                &req(&[own, ("origin", "https://evil.example")], "/api/board"),
                9
            )
            .is_some()
        );
        let good = [
            own,
            ("origin", "http://127.0.0.1:9"),
            ("x-ratchet-board", "1"),
            ("x-ratchet-token", "t0k"),
            ("content-type", "application/json"),
        ];
        assert!(refused_action(&req(&good, "/api/action"), 9, "t0k").is_none());
        for drop in 1..good.len() {
            let less: Vec<(&str, &str)> = good
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != drop)
                .map(|(_, h)| *h)
                .collect();
            assert!(
                refused_action(&req(&less, "/api/action"), 9, "t0k").is_some(),
                "without {:?}",
                good[drop]
            );
        }
        let mut wrong = good;
        wrong[3] = ("x-ratchet-token", "t0K");
        assert!(refused_action(&req(&wrong, "/api/action"), 9, "t0k").is_some());
        assert_eq!(unescape("dev%2Fa+b"), "dev/a b");
    }
}

//! The board: panels composed from the core's own and a fake plugin's `ui` answer, checked, ordered,
//! hidden and filtered; read-only while composed; served on loopback, where reads need nothing and an
//! action needs the run's token, the board's header and its own Origin, and runs only what a panel
//! declared, with the values a row offered, through the core as if typed; and the daemon serving it
//! with `[serve.board]`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests"
)]

use crate::common;

use cli::board::http::{Options, Runner, Server};
use client::host::{InProcess, Serve};
use client::plugin::{self, Plugin};
use client::protocol::{CommandDef, Describe, VERSION};
use common::{Team, Who, plugins, refusing};
use serde_json::{Value as Json, json};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// A plugin that answers `ui` with a panel holding an action, a panel the core must refuse, and a
/// row whose link isn't one; that tries to sign while it answers; and whose `poke` command writes down
/// what it was given.
fn fake(io: &mut dyn client::plugin::Io, env: &std::collections::BTreeMap<String, String>) {
    plugin::serve(io, env, |p: &mut Plugin| match p.op() {
        "describe" => Ok(plugin::describe(&Describe {
            protocol: VERSION,
            name: "fakeui".into(),
            version: "0".into(),
            roles: vec!["service".into()],
            commands: vec![CommandDef {
                name: "fakeui".into(),
                about: "poke <thing>".into(),
            }],
            config: Some("fakeui".into()),
            queries: vec!["ui".into()],
            ..Describe::default()
        })),
        "query" if p.field("method") == Some("ui") => {
            let signed = p.sign(vec![json!({ "kind": "x-test.note", "body": {} })]);
            let viewer = p
                .request
                .pointer("/params/viewer")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            Ok(json!({ "panels": [
                { "id": "things", "type": "list", "title": "Things", "order": 5,
                  "actions": [
                    { "id": "poke", "label": "Poke", "command": ["fakeui", "poke", "{thing}", "{note}"],
                      "args": { "thing": { "type": "id" }, "note": { "type": "text", "input": true, "maxLength": 40 } } } ],
                  "items": [
                    { "title": "thing one", "people": ["dev/b"], "tone": "person",
                      "links": [{ "label": "x", "url": "javascript:alert(1)" }, { "label": "docs", "url": "https://example.org/t1" }],
                      "actions": [{ "action": "poke", "values": { "thing": "t1" } }] },
                    { "title": format!("viewer {viewer}"), "detail": match signed {
                        Ok(_) => "signed".to_string(), Err(e) => format!("refused: {e}") } },
                    { "title": "" } ] },
                { "id": "bad", "type": "html", "title": "markup" },
            ] }))
        }
        "command" => {
            let log = p
                .config()
                .get("log")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let line = format!(
                "{} {}\n",
                p.field("command").unwrap_or(""),
                p.args().join(" ")
            );
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)?;
            f.write_all(line.as_bytes())?;
            p.say("poked")?;
            Ok(json!({}))
        }
        _ => Ok(json!({})),
    });
}

fn launcher() -> InProcess {
    let f: Serve = Arc::new(fake);
    plugins(refusing(), refusing()).serve("fakeui", f)
}

fn run(who: &Who, dir: &Path, args: &[&str]) -> Result<String, String> {
    who.run_with(dir, args, Box::new(launcher()))
}

fn board_team(extra: &str) -> (Team, PathBuf) {
    let t = Team::new(|s| s);
    let log = t.root.path().join("poked.log");
    let path = t.a.join("ratchet.toml");
    let text = std::fs::read_to_string(&path).unwrap().replace(
        "[plugins]\ngit = \"\"\n",
        "[plugins]\ngit = \"\"\nreview = \"\"\nfakeui = \"\"\n",
    ) + &format!(
        "\n[fakeui]\nlog = '{}'\n\n[serve.board]\nport = 0\nrefresh = 2\n{extra}\n",
        log.display().to_string().replace('\\', "/")
    );
    std::fs::write(&path, text).unwrap();
    (t, log)
}

fn data(who: &Who, dir: &Path, more: &[&str]) -> Json {
    let mut args = vec!["board", "data", "--json"];
    args.extend(more);
    let out = run(who, dir, &args).unwrap();
    serde_json::from_str(out.lines().last().unwrap()).unwrap()
}

fn panel<'a>(b: &'a Json, id: &str) -> Option<&'a Json> {
    b["panels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == id)
}

#[test]
fn panels_come_from_the_core_and_plugins_checked_in_order() {
    let (t, _) = board_team("people = [\"dev/*\"]");
    let (p, _) = t.propose_branch("feature", "src/new.txt");
    let b = data(&t.dev_a, &t.a, &[]);
    let ids: Vec<&str> = b["panels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "fakeui.things",
            "ratchet.lines",
            "review.findings",
            "review.recurring",
            "review.queue",
            "ratchet.machines",
            "ratchet.history"
        ],
        "by each panel's order"
    );
    assert_eq!(b["viewer"]["seat"], "dev/a");
    assert_eq!(b["people"], json!(["dev/a", "dev/b"]));
    let notes = b["notes"].to_string();
    assert!(
        notes.contains("panel `bad`"),
        "a panel of no known type is refused: {notes}"
    );
    assert!(
        notes.contains("left out"),
        "the row with no title is: {notes}"
    );

    // The plugin's panel: its action declared, its row's link that isn't one gone, and the plugin's
    // attempt to sign while it answered refused.
    let things = panel(&b, "fakeui.things").unwrap();
    assert_eq!(
        things["actions"]["poke"]["command"],
        json!(["fakeui", "poke", "{thing}", "{note}"])
    );
    let one = &things["items"][0];
    assert_eq!(one["links"].as_array().unwrap().len(), 1);
    assert_eq!(one["actions"][0]["values"], json!({ "thing": "t1" }));
    assert_eq!(things["items"][1]["title"], "viewer dev/a");
    assert!(
        things["items"][1]["detail"]
            .as_str()
            .unwrap()
            .contains("in a read"),
        "{}",
        things["items"][1]
    );
    assert!(
        !run(&t.dev_a, &t.a, &["status", "--json"])
            .unwrap()
            .contains("x-test.note"),
        "nothing was signed"
    );

    // Lines of work, from the review plugin's queue: the proposal waits on a review and a decision
    // by someone other than its author, amber, and offers an approval.
    let lines = panel(&b, "ratchet.lines").unwrap();
    let card = lines["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_str().unwrap().contains(&p))
        .unwrap_or_else(|| panic!("no card for {p}: {lines}"));
    assert_eq!(card["column"], "review");
    assert_eq!(card["tone"], "person");
    let waits = card["waits"].as_array().unwrap();
    assert!(
        waits
            .iter()
            .any(|w| w["on"] == "person" && w["who"] == json!(["dev/b"])),
        "{card}"
    );
    assert!(
        waits
            .iter()
            .any(|w| w["on"] == "agents" && w["text"].as_str().unwrap().contains("CI")),
        "{card}"
    );
    assert_eq!(card["actions"][0]["action"], "approve");
    assert_eq!(
        lines["actions"]["approve"]["command"],
        json!(["approve", "{proposal}"])
    );

    // History: the proposal, newest first.
    let history = panel(&b, "ratchet.history").unwrap();
    assert!(
        history["items"][0]["title"]
            .as_str()
            .unwrap()
            .contains("by dev/a"),
        "{history}"
    );

    // Filtered to one person: the rows that name them, and the rows that name nobody.
    let mine = data(&t.dev_a, &t.a, &["--who", "dev/b"]);
    assert_eq!(
        panel(&mine, "fakeui.things").unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let none = data(&t.dev_a, &t.a, &["--who", "someone/else"]);
    assert_eq!(
        panel(&none, "fakeui.things").unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        panel(&none, "ratchet.lines").unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn order_and_visibility_are_the_teams() {
    let (t, _) = board_team(
        "order = [\"ratchet.history\", \"fakeui\"]\nhide = [\"ratchet.machines\", \"review\"]",
    );
    let b = data(&t.dev_a, &t.a, &[]);
    let ids: Vec<&str> = b["panels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    // First what `order` names, a panel or all of a plugin's; then the rest by their own order; none of
    // what `hide` names, a panel or all of a plugin's.
    assert_eq!(ids, ["ratchet.history", "fakeui.things", "ratchet.lines"]);
}

// ---- the server

struct InProcessRunner {
    who: Who,
    dir: PathBuf,
}

impl Runner for InProcessRunner {
    fn run(&self, args: &[String]) -> Result<String, String> {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        run(&self.who, &self.dir, &a)
    }
}

fn start(who: &Who, dir: &Path, actions: bool) -> (Server, String, PathBuf) {
    let serve = dir.join(".git/ratchet/board-test");
    let opts = Options {
        port: 0,
        refresh: Duration::from_secs(2),
        actions,
        frame_ancestors: Vec::new(),
        token_file: serve.join("board.token"),
        log_file: serve.join("board.log"),
    };
    let s = Server::start(
        opts,
        Arc::new(InProcessRunner {
            who: who.clone(),
            dir: dir.to_path_buf(),
        }),
    )
    .unwrap();
    let token = std::fs::read_to_string(serve.join("board.token"))
        .unwrap()
        .trim()
        .to_string();
    (s, token, serve)
}

struct Answer {
    status: u16,
    head: String,
    body: String,
}

fn http(s: &Server, method: &str, path: &str, headers: &[(&str, String)], body: &str) -> Answer {
    let mut stream = TcpStream::connect(s.addr()).unwrap();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    stream.write_all(req.as_bytes()).unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    Answer {
        status: head.split_whitespace().nth(1).unwrap().parse().unwrap(),
        head: head.to_ascii_lowercase(),
        body: body.to_string(),
    }
}

fn host(s: &Server) -> (&'static str, String) {
    ("Host", format!("127.0.0.1:{}", s.addr().port()))
}

fn origin(s: &Server) -> (&'static str, String) {
    ("Origin", format!("http://127.0.0.1:{}", s.addr().port()))
}

/// Everything an action's POST must carry.
fn good(s: &Server, token: &str) -> Vec<(&'static str, String)> {
    vec![
        host(s),
        origin(s),
        ("Content-Type", "application/json".into()),
        ("X-Ratchet-Board", "1".into()),
        ("X-Ratchet-Token", token.into()),
    ]
}

fn without(h: &[(&'static str, String)], name: &str) -> Vec<(&'static str, String)> {
    h.iter().filter(|(k, _)| *k != name).cloned().collect()
}

fn with(h: &[(&'static str, String)], name: &'static str, v: &str) -> Vec<(&'static str, String)> {
    let mut out = without(h, name);
    out.push((name, v.to_string()));
    out
}

#[test]
fn the_page_and_its_reads_are_served_from_loopback_to_its_own_origin() {
    let (t, _) = board_team("");
    let (s, token, dir) = start(&t.dev_a, &t.a, true);
    assert!(s.url().starts_with("http://127.0.0.1:"));
    // The token file's mode is a Unix permission.
    #[cfg(not(unix))]
    let _ = dir;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("board.token"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "the token is the user's alone");
    }
    let page = http(&s, "GET", "/", &[host(&s)], "");
    assert_eq!(page.status, 200);
    assert!(
        page.body.contains(&format!("content=\"{token}\"")),
        "the token is in the page"
    );
    assert!(
        page.head.contains("frame-ancestors 'none'"),
        "{}",
        page.head
    );
    assert!(page.head.contains("default-src 'none'"));
    assert!(page.head.contains("x-frame-options: deny"));
    // Every asset the page names is served from here, and nothing else is named.
    for asset in cli::board::http::ASSETS {
        let a = http(&s, "GET", asset, &[host(&s)], "");
        assert_eq!(a.status, 200, "{asset}");
    }
    for attr in ["src=\"", "href=\""] {
        for part in page.body.split(attr).skip(1) {
            let target = part.split('"').next().unwrap();
            assert!(
                cli::board::http::ASSETS.contains(&target),
                "the page names {target}"
            );
        }
    }

    // A page on another name for this address (DNS rebinding) gets nothing.
    let rebound = http(
        &s,
        "GET",
        "/",
        &[("Host", format!("board.example:{}", s.addr().port()))],
        "",
    );
    assert_eq!(rebound.status, 421);
    assert!(!rebound.body.contains(&token));

    let b = http(&s, "GET", "/api/board?who=me", &[host(&s)], "");
    assert_eq!(b.status, 200, "{}", b.body);
    let j: Json = serde_json::from_str(&b.body).unwrap();
    assert_eq!(j["who"], "dev/a");
    assert!(panel(&j, "fakeui.things").is_some());
    // Another site's page may not read it.
    let cross = http(
        &s,
        "GET",
        "/api/board",
        &[host(&s), ("Sec-Fetch-Site", "cross-site".into())],
        "",
    );
    assert_eq!(cross.status, 403);
    let other = http(
        &s,
        "GET",
        "/api/board",
        &[host(&s), ("Origin", "https://site.example".into())],
        "",
    );
    assert_eq!(other.status, 403);
    s.stop();
}

#[test]
fn an_action_needs_the_token_the_header_and_the_origin_and_runs_only_what_was_offered() {
    let (t, log) = board_team("");
    let (s, token, dir) = start(&t.dev_a, &t.a, true);
    let body = json!({ "panel": "fakeui.things", "action": "poke", "values": { "thing": "t1", "note": "go" } })
        .to_string();
    let h = good(&s, &token);
    // Each of what an action carries, missing or wrong, is refused, and nothing runs.
    for (why, headers) in [
        ("no token", without(&h, "X-Ratchet-Token")),
        (
            "a wrong token",
            with(&h, "X-Ratchet-Token", &"0".repeat(64)),
        ),
        ("no board header", without(&h, "X-Ratchet-Board")),
        ("no Origin", without(&h, "Origin")),
        ("another Origin", with(&h, "Origin", "https://site.example")),
        (
            "the other loopback name's port",
            with(&h, "Origin", "http://127.0.0.1:1"),
        ),
        ("a form's body", with(&h, "Content-Type", "text/plain")),
        (
            "a cross-site fetch",
            with(&h, "Sec-Fetch-Site", "cross-site"),
        ),
    ] {
        let a = http(&s, "POST", "/api/action", &headers, &body);
        assert_eq!(a.status, 403, "{why}: {}", a.body);
    }
    // A preflight gets no permission to send any of them.
    let pre = http(&s, "OPTIONS", "/api/action", &[host(&s), origin(&s)], "");
    assert_eq!(pre.status, 405);
    assert!(!pre.head.contains("access-control-allow"));
    assert!(!log.exists(), "nothing ran");

    // What no panel declared, or a value no row offered, or a typed value that doesn't fit: refused.
    for (why, b) in [
        (
            "an undeclared action",
            json!({ "panel": "fakeui.things", "action": "drop", "values": {} }),
        ),
        (
            "a value no row offered",
            json!({ "panel": "fakeui.things", "action": "poke", "values": { "thing": "t2", "note": "go" } }),
        ),
        (
            "a typed option",
            json!({ "panel": "fakeui.things", "action": "poke", "values": { "thing": "t1", "note": "--key=x" } }),
        ),
        (
            "too long",
            json!({ "panel": "fakeui.things", "action": "poke", "values": { "thing": "t1", "note": "x".repeat(41) } }),
        ),
        (
            "another panel",
            json!({ "panel": "fakeui.other", "action": "poke", "values": {} }),
        ),
    ] {
        let a = http(&s, "POST", "/api/action", &h, &b.to_string());
        assert_eq!(a.status, 422, "{why}: {}", a.body);
    }
    assert!(!log.exists(), "nothing ran");

    // With everything: it runs through the core, as typed, and is logged.
    let a = http(&s, "POST", "/api/action", &h, &body);
    assert_eq!(a.status, 200, "{}", a.body);
    let j: Json = serde_json::from_str(&a.body).unwrap();
    assert_eq!(j["ok"], true, "{j}");
    assert_eq!(j["ran"], json!(["fakeui", "poke", "t1", "go"]));
    assert!(j["output"].as_str().unwrap().contains("poked"));
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "poke t1 go\n");
    let logged = std::fs::read_to_string(dir.join("board.log")).unwrap();
    assert!(
        logged.contains("\"ran\":[\"fakeui\",\"poke\",\"t1\",\"go\"]"),
        "{logged}"
    );
    s.stop();

    // A read-only board runs nothing.
    let (s, token, _) = start(&t.dev_a, &t.a, false);
    let a = http(&s, "POST", "/api/action", &good(&s, &token), &body);
    assert_eq!(a.status, 403);
    assert!(a.body.contains("actions are off"));
    s.stop();
}

#[test]
fn a_core_action_is_signed_by_the_boards_own_person_with_every_rule() {
    let (t, _) = board_team("");
    let (p, _) = t.propose_branch("feature", "src/new.txt");
    t.dev_b.ok(&t.b, &["sync"]);
    // dev/b's board offers dev/b an approval of dev/a's work.
    let (s, token, _) = start(&t.dev_b, &t.b, true);
    let b: Json =
        serde_json::from_str(&http(&s, "GET", "/api/board", &[host(&s)], "").body).unwrap();
    let card = panel(&b, "ratchet.lines").unwrap()["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_str().unwrap().contains(&p))
        .cloned()
        .unwrap();
    let id = card["actions"][0]["values"]["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    let a = http(
        &s,
        "POST",
        "/api/action",
        &good(&s, &token),
        &json!({ "panel": "ratchet.lines", "action": "approve", "values": { "proposal": id } })
            .to_string(),
    );
    assert_eq!(a.status, 200, "{}", a.body);
    let status = t.dev_b.ok(&t.b, &["status", &p, "--json"]);
    assert!(
        status.contains("\"action\":\"approve\"") && status.contains("\"by\":\"dev/b\""),
        "{status}"
    );
    s.stop();
}

// ---- the daemon

#[test]
fn the_daemon_serves_the_board_with_serve_board() {
    let (t, _) = board_team("");
    let a = &t.a;
    // The daemon composes and acts through `ratchet` processes; here a stand-in that answers
    // `board data` and writes down anything else.
    let ran = t.root.path().join("ran.log");
    let board = json!({ "generated": 1, "refresh": 2, "actions": true, "viewer": { "seat": "dev/a" },
        "people": ["dev/a"], "notes": [], "panels": [
            { "id": "x.p", "plugin": "x", "type": "list", "title": "P", "items": [
                { "title": "one", "people": [], "actions": [{ "action": "go", "values": {} }] }],
              "actions": { "go": { "id": "go", "label": "Go", "command": ["x", "go"], "args": {} } } } ] });
    let ran_s = ran.to_string_lossy().replace('\\', "/");
    let Some(script) = common::python_program(
        t.root.path(),
        "fake-ratchet",
        &format!(
            "import sys\nargs = ' '.join(sys.argv[1:])\n\
             if 'board data --json' in args:\n    print({board:?})\n\
             else:\n    open('{ran_s}', 'a', newline='').write(args + '\\n')\n",
            board = board.to_string()
        ),
    ) else {
        eprintln!("no Python 3 here: the daemon's stand-in needs it");
        return;
    };
    let who = t.dev_a.with("RATCHET_SELF", script.to_str().unwrap());
    let h = {
        let (who, dir) = (who.clone(), a.clone());
        std::thread::spawn(move || run(&who, &dir, &["serve", "--remote", "", "--for", "60"]))
    };
    let mut url = String::new();
    for _ in 0..200 {
        if let Ok(out) = run(&who, a, &["board", "url"]) {
            url = out.trim().to_string();
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    let port: u16 = url
        .trim_end_matches('/')
        .rsplit(':')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let get = |path: &str, headers: &[(&str, String)]| {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut req = format!("GET {path} HTTP/1.1\r\n");
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        stream.write_all(req.as_bytes()).unwrap();
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        text
    };
    let host = ("Host", format!("127.0.0.1:{port}"));
    let b = get("/api/board", std::slice::from_ref(&host));
    assert!(b.starts_with("HTTP/1.1 200"), "{b}");
    assert!(b.contains("\"x.p\""), "{b}");
    let token = std::fs::read_to_string(a.join(".git/ratchet/serve/board.token")).unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let body = json!({ "panel": "x.p", "action": "go", "values": {} }).to_string();
    write!(
        stream,
        "POST /api/action HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nX-Ratchet-Board: 1\r\nX-Ratchet-Token: {}\r\nContent-Length: {}\r\n\r\n{body}",
        token.trim(),
        body.len()
    )
    .unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
    let ran = std::fs::read_to_string(&ran).unwrap();
    assert!(
        ran.contains("x go") && ran.contains("-C"),
        "as the daemon's own identity: {ran}"
    );
    run(&who, a, &["serve", "stop"]).unwrap();
    h.join().unwrap().unwrap();
    assert!(
        run(&who, a, &["board", "url"])
            .unwrap_err()
            .contains("no daemon"),
        "gone with the daemon"
    );
}

// ---- the shipped plugins' panels

#[test]
fn the_shipped_plugins_add_their_panels() {
    let t = Team::new(|s| {
        s.replace(
            "[plugins]\ngit = \"\"\n",
            "[plugins]\ngit = \"\"\nflow = \"\"\nreview = \"\"\nwork = \"\"\nsession = \"\"\ngithub = \"\"\nlinear = \"\"\n",
        )
        .replace("[github]\n", "[github]\nrepo = \"owner/name\"\n")
        .replace("[linear]\n", "[linear]\nweb = \"https://tracker.example/team\"\n")
    });
    let (p, sha) = t.propose_branch("feature", "src/new.txt");
    let (a, b) = (&t.a, &t.b);
    t.dev_a
        .ok(a, &["--push", "origin", "linear", "link", &p, "ENG-9"]);
    t.dev_b.ok(b, &["sync"]);
    let reviewer = t
        .dev_b
        .with("RATCHET_MACHINE", "box-b")
        .with("GITHUB_TOKEN", "t");
    reviewer.ok(
        b,
        &["--push", "origin", "work", "claim", "--actions", "review"],
    );
    reviewer.ok(
        b,
        &[
            "--push",
            "origin",
            "finding",
            "add",
            &p,
            "--severity",
            "high",
            "--verdict",
            "confirmed",
            "--summary",
            "a check is missing",
        ],
    );
    // A session held on this machine, as the runner leaves one.
    let held = b.join(".git/ratchet/session/s-1");
    std::fs::create_dir_all(&held).unwrap();
    std::fs::write(
        held.join("record.json"),
        json!({ "id": "s-1", "state": "held", "role": "author", "agent": "some-agent", "kind": "local",
                "item": { "item": "respond" }, "hold": { "why": "uncommitted work" },
                "usage": { "input_tokens": 1200, "output_tokens": 300, "cost": "0.04" } })
        .to_string(),
    )
    .unwrap();
    let head = sha.clone();
    let (gh, _) = common::fake(move |r: &ratchet_http::Request| {
        let pr = json!({ "number": 7, "title": "Add a file", "html_url": "https://forge.example/owner/name/pull/7",
                         "head": { "sha": head, "ref": "feature" }, "base": { "ref": "main" } });
        let body = if r.url.contains("/pulls?state=open") {
            json!([pr]).to_string()
        } else if r.url.contains("/status") {
            json!({ "state": "pending", "statuses": [{ "context": "ratchet", "state": "pending" }] }).to_string()
        } else {
            "{}".into()
        };
        ratchet_http::Response { status: 200, body }
    });
    let launcher = move || {
        let f: Serve = Arc::new(fake);
        plugins(gh.clone(), refusing())
            .serve("session", Arc::new(ratchet_session::serve))
            .serve("fakeui", f)
    };
    let out = reviewer
        .run_with(b, &["board", "data", "--json"], Box::new(launcher()))
        .unwrap();
    let board: Json = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    let notes = board["notes"].to_string();
    let get = |id: &str| {
        panel(&board, id)
            .unwrap_or_else(|| panic!("no {id}: {notes}"))
            .clone()
    };

    let findings = get("review.findings");
    let f = &findings["items"][0];
    assert_eq!(f["cells"]["summary"]["text"], "a check is missing");
    assert_eq!(
        f["tone"], "person",
        "a blocking finding waits on a person: {f}"
    );
    assert!(!get("review.queue")["items"].as_array().unwrap().is_empty());

    let claims = get("work.claims");
    let c = &claims["items"][0];
    assert_eq!(c["cells"]["machine"]["text"], "box-b");
    assert_eq!(c["cells"]["state"]["text"], "holds");
    assert_eq!(c["actions"][0]["action"], "release");

    let pulls = get("github.pulls");
    let pr = &pulls["items"][0];
    assert_eq!(
        pr["cells"]["pr"]["url"],
        "https://forge.example/owner/name/pull/7"
    );
    assert_eq!(pr["cells"]["proposal"]["text"], p.as_str());
    assert_eq!(pr["cells"]["statuses"]["text"], "ratchet pending");
    assert_eq!(pr["people"], json!(["dev/a"]));

    let issues = get("linear.issues");
    assert_eq!(
        issues["items"][0]["cells"]["issue"]["url"],
        "https://tracker.example/team/issue/ENG-9"
    );

    let holds = get("session.holds");
    assert_eq!(holds["items"][0]["detail"], "held: uncommitted work");
    let argv = cli::board::panel::resolve(
        &holds,
        "release",
        json!({ "session": "s-1" }).as_object().unwrap(),
    )
    .unwrap();
    assert_eq!(argv, ["session", "release", "s-1"]);
    assert_eq!(
        get("session.usage")["items"][0]["cells"]["input"]["text"],
        "1200"
    );
    assert!(get("session.questions")["actions"]["answer"]["args"]["text"]["input"] == true);

    // A claim given back from the board: through the core, as its own signer.
    let claim = c["actions"][0]["values"]["claim"]
        .as_str()
        .unwrap()
        .to_string();
    let argv = cli::board::panel::resolve(
        &claims,
        "release",
        json!({ "claim": claim }).as_object().unwrap(),
    )
    .unwrap();
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    reviewer.run_with(b, &args, Box::new(launcher())).unwrap();
    let out = reviewer
        .run_with(b, &["board", "data", "--json"], Box::new(launcher()))
        .unwrap();
    let board: Json = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    let c = &panel(&board, "work.claims").unwrap()["items"][0];
    assert_eq!(c["cells"]["state"]["text"], "released");
    assert!(c["actions"].as_array().unwrap().is_empty());
}

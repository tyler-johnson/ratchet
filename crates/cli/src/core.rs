//! The host: a repository's constitution and store, the plugins it names, conversations with them, the
//! asks they make, the drafts they hand in, and the hooks after each command.

use crate::Ctx;
use crate::args::Args;
use client::constitution::{FILE, SourceT, Toml};
use client::host::{self, Conn};
use client::keys::{self, KeyHolder, Pick};
use client::protocol::{self, Describe, HOOKS, KindDef};
use client::publish::{self, Target};
use client::sign::Me;
use client::state::{self, BlockInfo, State};
use client::store::{GitRefs, Store};
use client::summary::Summary;
use client::{Error, Result, hex, json, schema};
use kernel::cbor::Value;
use kernel::{Digest, Manifest, Root};
use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// The seat a key speaks for on this machine, none, or why its setting names no seat here (P439).
type SeatSetting = std::result::Result<Option<Digest>, String>;

/// A revision a domain found: its canonical name, root and manifest.
pub(crate) type Found = (String, Digest, Manifest);

/// Whose key signs a plugin's drafts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Signing {
    /// The user's: `--key`, `--key-env` or `RATCHET_KEY`.
    User,
    /// A source's own, from `[source.<name>]`.
    Source(String),
}

/// A repository with ratchet in it, and the plugins it names.
pub(crate) struct Core<'a> {
    pub(crate) ctx: &'a mut Ctx,
    pub(crate) root: PathBuf,
    pub(crate) toml: Toml,
    pub(crate) store: GitRefs,
    pub(crate) pick: Pick,
    /// `--push <remote>`: where drafts and signing commands publish.
    pub(crate) push: Option<String>,
    describes: BTreeMap<String, Describe>,
    roots: BTreeMap<(String, String), Option<Found>>,
    /// The state of the version last loaded, kept while nothing moves the store, and advanced when
    /// something does: see [`Core::state_at`].
    memo: RefCell<Option<Rc<State>>>,
    /// The records of signature checks loads give the kernel and keep, opened at the first load: none
    /// where the user has no config directory, or `RATCHET_CHECK_ALL` is set.
    checks: std::cell::OnceCell<Option<client::cache::Checks>>,
    /// A read, as the board's: no plugin may have anything signed, start an agent, resolve a signal or
    /// run a domain method that writes, however deep the asks go.
    pub(crate) read_only: bool,
}

/// What hooks compare: each proposal's state, and the trusted signals.
pub(crate) struct Snapshot {
    words: BTreeMap<Digest, (String, String)>,
    signals: BTreeSet<Digest>,
}

/// The repository's root: the nearest directory up from `dir` holding `ratchet.toml`.
pub(crate) fn find_root(dir: &Path) -> Option<PathBuf> {
    let mut at = Some(dir);
    while let Some(d) = at {
        if d.join(FILE).is_file() {
            return Some(d.to_path_buf());
        }
        at = d.parent();
    }
    None
}

fn timeout(ctx: &Ctx) -> Duration {
    let secs = ctx
        .env
        .var("RATCHET_PLUGIN_TIMEOUT")
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    Duration::from_secs(secs)
}

impl<'a> Core<'a> {
    pub(crate) fn open(ctx: &'a mut Ctx, a: &Args) -> Result<Core<'a>> {
        let root = find_root(&ctx.env.cwd).ok_or_else(|| {
            Error::new(format!(
                "no {FILE} here or above {}: run `ratchet init --template`",
                ctx.env.cwd.display()
            ))
        })?;
        let toml = Toml::parse(&std::fs::read_to_string(root.join(FILE))?)?;
        Ok(Core {
            store: GitRefs::open(&root),
            root,
            toml,
            pick: Pick {
                key: a.opt("key").map(str::to_string),
                env: a.opt("key-env").map(str::to_string),
                signer: a.opt("signer").map(str::to_string),
            },
            push: a.opt("push").map(str::to_string),
            ctx,
            describes: BTreeMap::new(),
            roots: BTreeMap::new(),
            memo: RefCell::new(None),
            checks: std::cell::OnceCell::new(),
            read_only: false,
        })
    }

    pub(crate) fn say(&mut self, line: impl AsRef<str>) -> Result<()> {
        self.ctx.say(line)
    }

    /// The state of the store's local version.
    pub(crate) fn load(&self) -> Result<Rc<State>> {
        self.state_at(None)
    }

    /// The state of a version of the store (the local one if none), loaded once per version in this
    /// process. The state kept is reused while the version asked for is the one it is of; for another, it
    /// is advanced to it, which reads only what the version adds when that is all it does, and loads it in
    /// full otherwise ([`State::advance`]). Either way it is what [`State::load`] gives for that version.
    pub(crate) fn state_at(&self, at: Option<&str>) -> Result<Rc<State>> {
        let head = match at {
            Some(v) => Some(v.to_string()),
            None => self.store.local()?,
        };
        let Some(head) = head else {
            // No ledger here: the load says so.
            return State::load(&self.store, None).map(Rc::new);
        };
        let mut memo = self.memo.borrow_mut();
        if let Some(s) = memo.as_ref()
            && s.head.as_deref() == Some(head.as_str())
        {
            return Ok(s.clone());
        }
        // A full load reads the store's content through the cache other processes left, and gives the
        // kernel the records of the signature checks they made.
        let checks = self.checks.get_or_init(|| {
            if self.ctx.env.var("RATCHET_CHECK_ALL").is_some() {
                return None;
            }
            let config = keys::config_dir(&self.ctx.env).ok()?;
            client::cache::Checks::open(&config, &self.store)
                .map_err(|why| note(&why))
                .ok()
        });
        let store = client::cache::Cached::with_checks(&self.store, checks.as_ref());
        // What the records' file made of this load, said once: records passed over, a secret made anew.
        let told = || {
            for why in checks.iter().flat_map(client::cache::Checks::notes) {
                note(&why);
            }
        };
        let state = match memo.take() {
            Some(kept) => {
                // Still held by a caller: that one keeps its version, and this advances a copy.
                let mut s = Rc::try_unwrap(kept).unwrap_or_else(|shared| (*shared).clone());
                let how = s.advance(&store, &head)?;
                // For tests: every advance compared with a load of the same version.
                if self.ctx.env.var("RATCHET_CHECK_STATE").is_some()
                    && matches!(how, state::Advanced::Added { .. })
                    && let Some(why) = s.differs(&State::load(&self.store, Some(&head))?)
                {
                    return Err(Error::new(format!(
                        "a state advanced to {head} differs from a load of it: {why}"
                    )));
                }
                s
            }
            None => State::load(&store, Some(&head))?,
        };
        told();
        let state = Rc::new(state);
        *memo = Some(state.clone());
        Ok(state)
    }

    /// Publishes as [`publish::publish`] does, on the state kept here.
    pub(crate) fn publish<F>(&self, me: &Me, to: &Target, make: F) -> Result<Vec<Digest>>
    where
        F: FnMut(&State, &mut client::sign::Signer) -> Result<Vec<(Digest, Vec<u8>)>>,
    {
        publish::publish_on(&self.store, me, to, || self.load(), make)
    }

    /// With `--push`, joins the remote's events first, so what was made there is found here, and notes a
    /// share it brings from a seat a key here doesn't speak for (P449).
    pub(crate) fn pull_for_push(&mut self) -> Result<()> {
        if let Some(r) = &self.push {
            publish::pull(&self.store, r)?;
            self.note_other_seats()?;
        }
        Ok(())
    }

    /// Says [`Core::other_seat_notes`].
    pub(crate) fn note_other_seats(&mut self) -> Result<()> {
        for note in self.other_seat_notes() {
            self.say(note)?;
        }
        Ok(())
    }

    /// Each live share for a key whose seat is set on this machine, from another seat, which the client never
    /// signs the key's work under, noted once in this clone: by the first command of any kind that sees it,
    /// a sync, a pull before `--push`, `ratchet land` or `ratchet serve`'s sync (P439, P449). The shares
    /// noted are kept in the clone's local state, `<git-common-dir>/ratchet/noted-shares`, each line a
    /// ledger's genesis id and a share's, so a restart notes none again, and a fresh clone notes each once
    /// again. Never fails the command: where the notes can't be read or kept, it says so.
    pub(crate) fn other_seat_notes(&self) -> Vec<String> {
        // Nothing names a seat here: nothing is read.
        if self.ctx.env.var("RATCHET_SEAT").is_none()
            && keys::seats(&self.ctx.env).is_ok_and(|f| f.is_empty())
        {
            return Vec::new();
        }
        match self.unnoted_other_seats() {
            Ok(notes) => notes,
            Err(e) => vec![format!(
                "note: shares from seats a key here doesn't speak for weren't checked: {e} (decisions P449)"
            )],
        }
    }

    fn unnoted_other_seats(&self) -> Result<Vec<String>> {
        let state = self.load()?;
        let Ok(view) = state.view() else {
            return Ok(Vec::new());
        };
        // A seats file that can't be read is noted by the stuck keys' notes (P448); the key `RATCHET_SEAT`
        // names a seat for is still read (P463).
        let (settings, _) = self.seats_for(&state, &state.share_keys());
        let set: Vec<(kernel::PublicKey, Digest)> = settings
            .into_iter()
            .filter_map(|(key, seat)| seat.ok().flatten().map(|seat| (key, seat)))
            .collect();
        if set.is_empty() {
            return Ok(Vec::new());
        }
        let publics: Vec<kernel::PublicKey> = set.iter().map(|(k, _)| *k).collect();
        let noted = self.noted_shares(&state)?;
        let mut fresh = Vec::new();
        let mut notes = Vec::new();
        for ((key, seat), ever) in set.iter().zip(state.shares_ever_of(&view, &publics)) {
            for s in ever.into_iter().filter(|s| s.live) {
                if s.seat == *seat || noted.contains(&s.id) || fresh.contains(&s.id) {
                    continue;
                }
                fresh.push(s.id);
                notes.push(format!(
                    "note: a share for agent key {}, {}, from seat {}, which it doesn't speak for: its seat \
                     setting here names `{}`, so the client never signs its work under it, and the share never \
                     takes the key (decisions P439, P449)",
                    keys::public_text(key),
                    hex::short(&s.id),
                    state.who(&s.id),
                    state.who(seat),
                ));
            }
        }
        if let Err(e) = self.keep_noted(&state, &fresh) {
            notes.push(format!(
                "note: these notes couldn't be kept, so the next command notes them again: {e} (decisions P449)"
            ));
        }
        Ok(notes)
    }

    fn noted_path(&self) -> Result<std::path::PathBuf> {
        Ok(self.store.local_dir()?.join("noted-shares"))
    }

    /// The shares of this ledger noted once already in this clone (P449).
    fn noted_shares(&self, state: &State) -> Result<BTreeSet<Digest>> {
        let path = self.noted_path()?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
            Err(e) => return Err(Error::new(format!("can't read {}: {e}", path.display()))),
        };
        let ledger = hex::digest(&state.lid());
        Ok(text
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter(|(at, _)| *at == ledger)
            .filter_map(|(_, id)| hex::parse_digest(id.trim()))
            .collect())
    }

    /// Keeps these shares as noted in this clone (P449), a line each, after a newline where the file doesn't
    /// end in one (P460).
    pub(crate) fn keep_noted(&self, state: &State, ids: &[Digest]) -> Result<()> {
        use std::io::Write as _;
        if ids.is_empty() {
            return Ok(());
        }
        let path = self.noted_path()?;
        let fail = |e: std::io::Error| Error::new(format!("can't write {}: {e}", path.display()));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let ledger = hex::digest(&state.lid());
        let lines: String = ids
            .iter()
            .map(|id| format!("{ledger} {}\n", hex::digest(id)))
            .collect();
        // A last line torn by a crash mid-append is ended first, so this append never joins it (R10-5 of K1's
        // tenth round, P460).
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .read(true)
            .open(&path)
            .and_then(|mut f| {
                use std::io::{Read as _, Seek as _};
                let len = f.metadata()?.len();
                let mut last = *b"\n";
                if let Some(at) = len.checked_sub(1) {
                    f.seek(std::io::SeekFrom::Start(at))?;
                    f.read_exact(&mut last)?;
                }
                let lead = if last == *b"\n" { "" } else { "\n" };
                f.write_all(format!("{lead}{lines}").as_bytes())
            })
            .map_err(fail)
    }

    pub(crate) fn target(&self) -> Target {
        Target {
            remote: self.push.clone(),
            also: Vec::new(),
        }
    }

    /// What holds the user's key: a key file, or the signer process with `--signer` or `RATCHET_SIGNER`.
    pub(crate) fn user_key(&self) -> Result<Box<dyn KeyHolder>> {
        keys::load(&self.ctx.env, &self.pick)
    }

    /// The grant the user's key signs under: its seat, or its newest share from the seat it speaks for on this
    /// ledger where `RATCHET_SEAT` or the seats file names one (P439, P446). A key holding a seat signs under
    /// it whatever the setting says, so its setting isn't read, and a seats file that can't be read stops
    /// only a key that needs it (P448).
    pub(crate) fn me(&self, state: &State) -> Result<Me> {
        let key = self.user_key()?;
        let public = key.public()?;
        let seat = if state.charter.seat_by_key(&public).is_empty() {
            keys::seat_of(&self.ctx.env, &state.lid(), &public, true)?.map(|(s, _)| s)
        } else {
            None
        };
        Me::find_as(state, key, seat.as_deref())
    }

    /// The seat a key speaks for on this machine, read on this ledger (P439, P446): `own` for the key a command
    /// signs with, which `RATCHET_SEAT` may name. None where nothing names one; refused where the name is no
    /// seat here, or the seats file can't be read or names the key twice (P448).
    pub(crate) fn seat_for(
        &self,
        state: &State,
        key: &kernel::PublicKey,
        own: bool,
    ) -> Result<Option<Digest>> {
        let Some((name, _)) = keys::seat_of(&self.ctx.env, &state.lid(), key, own)? else {
            return Ok(None);
        };
        state.seat_named(&name).map(Some).ok_or_else(|| {
            Error::new(format!(
                "key {}'s seat setting names `{name}`, which is no seat here: `ratchet key seat` names one of \
                 this ledger's (decisions P439)",
                keys::public_text(key)
            ))
        })
    }

    /// [`Core::seat_for`] for each of these keys, as a sync reads them, the seats file read once and each
    /// seat's name looked up once: each key with the seat it speaks for on this ledger, none, or why its
    /// setting names no seat. `RATCHET_SEAT` names the seat of the key this command signs with, read before
    /// the file, as it is for its signing (P447). Where the seats file can't be read, why, once, and only the
    /// key `RATCHET_SEAT` names a seat for is read: no other key's setting is read as naming no seat (P448,
    /// P463).
    pub(crate) fn seats_for(
        &self,
        state: &State,
        keys: &[kernel::PublicKey],
    ) -> (Vec<(kernel::PublicKey, SeatSetting)>, Option<String>) {
        let ledger = state.lid();
        let file = keys::seats(&self.ctx.env);
        let by_env = self.ctx.env.var("RATCHET_SEAT").map(str::to_string);
        let own = match by_env {
            Some(_) => self.user_key().and_then(|k| k.public()).ok(),
            None => None,
        };
        let mut named: BTreeMap<String, Option<Digest>> = BTreeMap::new();
        let settings = keys
            .iter()
            .filter_map(|key| {
                // The variable first, as signing reads it, so a file that can't be read stops none of it
                // (ENVFILE of K1's tenth-round compare, P463).
                let name = match (&by_env, own == Some(*key), &file) {
                    (Some(seat), true, _) => Ok(Some(seat.clone())),
                    (_, _, Ok(file)) => file.get(&ledger, key).map_err(|e| e.0),
                    (_, _, Err(_)) => return None,
                };
                let seat = name.and_then(|name| match name {
                    None => Ok(None),
                    Some(name) => {
                        let found = *named
                            .entry(name.clone())
                            .or_insert_with(|| state.seat_named(&name));
                        found.map(Some).ok_or_else(|| {
                            format!(
                                "key {}'s seat setting names `{name}`, which is no seat here: `ratchet key \
                                 seat` names one of this ledger's (decisions P439)",
                                keys::public_text(key)
                            )
                        })
                    }
                });
                Some((*key, seat))
            })
            .collect();
        (settings, file.err().map(|e| e.0))
    }

    pub(crate) fn commons(&self, a: &Args) -> String {
        a.opt("commons")
            .map_or_else(|| self.toml.default_commons(), str::to_string)
    }

    // ---- plugins

    /// What plugins see of the environment: everything but keys. A key passed with `--key-env`, and each
    /// source's, stays with the core, and so does the signer's socket.
    pub(crate) fn plugin_env(&self) -> BTreeMap<String, String> {
        let mut hidden: BTreeSet<String> = ["RATCHET_KEY", "RATCHET_SIGNER"]
            .into_iter()
            .map(str::to_string)
            .collect();
        hidden.extend(self.pick.env.clone());
        hidden.extend(self.toml.source.values().filter_map(|s| s.key_env.clone()));
        let mut env: BTreeMap<String, String> = self
            .ctx
            .env
            .vars
            .iter()
            .filter(|(k, _)| !hidden.contains(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        // A key in this process's environment can be read by any process of the same user, so a
        // plugin that would run someone else's code must know: it refuses to.
        let in_env = self.pick.env.is_some() || self.ctx.env.var("RATCHET_KEY").is_some();
        env.remove("RATCHET_SIGNING_KEY_IN_ENV");
        if in_env {
            env.insert("RATCHET_SIGNING_KEY_IN_ENV".into(), "1".into());
        }
        env
    }

    /// How to start a plugin: `[plugins]`, else `ratchet-<name>` on the `PATH`.
    pub(crate) fn argv(&self, name: &str) -> Option<Vec<String>> {
        let path = self.ctx.env.var("PATH");
        match self.toml.plugins.get(name) {
            Some(client::constitution::PluginT::Argv(argv)) if !argv.is_empty() => {
                Some(argv.clone())
            }
            Some(client::constitution::PluginT::Path(p)) if !p.is_empty() => {
                let p = Path::new(p);
                Some(vec![
                    if p.is_absolute() {
                        p.to_path_buf()
                    } else {
                        self.root.join(p)
                    }
                    .to_string_lossy()
                    .into_owned(),
                ])
            }
            _ => host::on_path(name, path).map(|p| vec![p.to_string_lossy().into_owned()]),
        }
    }

    pub(crate) fn installed(&self, name: &str) -> bool {
        self.ctx.launcher.has(name) || self.argv(name).is_some()
    }

    fn conn(&self, name: &str) -> Result<Box<dyn Conn>> {
        let argv = self.argv(name);
        self.ctx
            .launcher
            .open(name, argv.as_deref(), &self.plugin_env(), &self.root)
    }

    /// A plugin's `describe`, checked, once per run.
    pub(crate) fn describe(&mut self, name: &str) -> Result<Describe> {
        if let Some(d) = self.describes.get(name) {
            return Ok(d.clone());
        }
        let mut conn = self.conn(name)?;
        conn.send(&protocol::request("describe", json!({})))?;
        let wait = timeout(self.ctx);
        let d: Describe = loop {
            match conn.recv(wait)? {
                Some(m) if m.get("say").is_some() => continue,
                Some(m) if m.get("done").is_some() => {
                    break serde_json::from_value(m.get("done").cloned().unwrap_or(Json::Null))
                        .map_err(|e| {
                            Error::new(format!(
                                "plugin `{name}` answered `describe` with something else: {e}"
                            ))
                        })?;
                }
                Some(m) if m.get("error").is_some() => {
                    return Err(Error::new(format!(
                        "plugin `{name}` failed `describe`: {}",
                        m.get("error").and_then(Json::as_str).unwrap_or("?")
                    )));
                }
                Some(_) => {
                    return Err(Error::new(format!(
                        "plugin `{name}` broke the protocol in `describe`"
                    )));
                }
                None => {
                    return Err(Error::new(format!(
                        "plugin `{name}` ended without answering `describe`"
                    )));
                }
            }
        };
        if let Some(problem) = d.problem() {
            return Err(Error::new(problem));
        }
        if d.name != name {
            return Err(Error::new(format!(
                "plugin `{name}` calls itself `{}`: rename one of them",
                d.name
            )));
        }
        self.describes.insert(name.to_string(), d.clone());
        Ok(d)
    }

    /// One conversation: the request, then says and asks until `done`. Returns the result.
    pub(crate) fn call(
        &mut self,
        name: &str,
        op: &str,
        fields: Json,
        signing: &Signing,
    ) -> Result<Json> {
        let d = self.describe(name)?;
        let config = d
            .config
            .as_deref()
            .map_or_else(|| json!({}), |s| self.toml.section(s));
        let mut req = protocol::request(op, fields);
        if let Some(o) = req.as_object_mut() {
            o.insert("config".into(), config);
            o.insert("repo".into(), json!(self.root.to_string_lossy()));
            o.entry("commons")
                .or_insert(json!(self.toml.default_commons()));
        }
        let mut conn = self.conn(name)?;
        conn.send(&req)?;
        let wait = timeout(self.ctx);
        loop {
            let Some(m) = conn.recv(wait)? else {
                return Err(Error::new(format!(
                    "plugin `{name}` ended without finishing `{op}`"
                )));
            };
            if let Some(text) = m.get("say").and_then(Json::as_str) {
                self.say(text)?;
            } else if let Some(method) = m.get("ask").and_then(Json::as_str) {
                let id = m.get("id").cloned().unwrap_or(Json::Null);
                let params = m.get("params").cloned().unwrap_or(json!({}));
                let reply = match self.answer(name, &d, method, &params, signing) {
                    Ok(result) => json!({ "id": id, "result": result }),
                    Err(e) => json!({ "id": id, "error": e.0 }),
                };
                conn.send(&reply)?;
            } else if let Some(done) = m.get("done") {
                let done = done.clone();
                if let Some(drafts) = done
                    .get("drafts")
                    .and_then(Json::as_array)
                    .filter(|d| !d.is_empty())
                {
                    if self.read_only {
                        return Err(Error::new(format!(
                            "plugin `{name}` drafted events in a read, which signs nothing"
                        )));
                    }
                    let drafts = drafts.clone();
                    self.sign_drafts(name, &d, &drafts, signing)?;
                }
                return Ok(done);
            } else if let Some(e) = m.get("error").and_then(Json::as_str) {
                return Err(Error::new(format!("{name}: {e}")));
            } else {
                return Err(Error::new(format!(
                    "plugin `{name}` wrote a message the protocol lacks: {m}"
                )));
            }
        }
    }

    fn answer(
        &mut self,
        plugin: &str,
        d: &Describe,
        method: &str,
        params: &Json,
        signing: &Signing,
    ) -> Result<Json> {
        let commons = params
            .get("commons")
            .and_then(Json::as_str)
            .map_or_else(|| self.toml.default_commons(), str::to_string);
        if self.read_only {
            let m = params.get("method").and_then(Json::as_str).unwrap_or("");
            let writes = matches!(method, "sign" | "resolve-signal" | "agent")
                || (method == "domain" && !matches!(m, "head" | "manifest" | "blob" | "file"));
            if writes {
                return Err(Error::new(format!(
                    "`{method}` in a read: the board's queries sign, start and change nothing"
                )));
            }
        }
        match method {
            "ledger" => {
                let state = self.load()?;
                Ok(json!({
                    "id": hex::digest(&state.lid()),
                    "commons": state.charter.commons,
                    "seats": state.charter.seats.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
                    "sources": self.toml.source.iter().map(|(n, s)| json!({ "name": n, "seat": s.seat, "kinds": s.kinds })).collect::<Vec<_>>(),
                    "settings": self.toml.commons.keys().map(|c| (c.clone(), self.toml.commons_settings(c))).collect::<serde_json::Map<_, _>>(),
                    "obligations": self.toml.obligation.iter().map(|(n, o)| json!({
                        "name": n, "commons": o.commons, "command": o.command.as_ref().map(|c| c.argv()),
                    })).collect::<Vec<_>>(),
                    "remote": self.toml.remote(),
                    // The version in force at the head, and whether a share's list binds there (P367).
                    "kernel": state.kernel_version()?,
                    "shares_bind": state.shares_bind(),
                }))
            }
            "status" => self.ask_status(&commons, params),
            "proposals" => {
                let state = self.load()?;
                let view = state.view()?;
                let chain = state.chain(&view, &commons)?;
                let all = params.get("all").and_then(Json::as_bool).unwrap_or(false);
                let mut out = Vec::new();
                for (id, _, _) in state.proposals(&commons) {
                    let s = crate::onto::summary(&self.toml, &state, &view, &chain, &commons, &id)?;
                    if all || (s.landed.is_none() && s.based) {
                        out.push(s.json());
                    }
                }
                Ok(Json::Array(out))
            }
            "events" => {
                let kind = params.get("kind").and_then(Json::as_str).unwrap_or("");
                let trusted_only = params
                    .get("trusted")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                let state = self.load()?;
                let def = self.kind_def(plugin, kind).ok().map(|(_, k)| k);
                let mut out = Vec::new();
                for (l, body) in state.domain(kind) {
                    let trusted = self.trusted(&state, kind, def.as_ref(), &l.event.under);
                    if trusted_only && !trusted {
                        continue;
                    }
                    out.push(event_json(&state, l, body, trusted));
                }
                Ok(Json::Array(out))
            }
            "domain" => {
                let m = params.get("method").and_then(Json::as_str).unwrap_or("");
                let p = params.get("params").cloned().unwrap_or(json!({}));
                self.domain(&commons, m, p)
            }
            "query" => {
                let target = params
                    .get("plugin")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string();
                if !self.installed(&target) {
                    return Ok(Json::Null);
                }
                let m = params.get("method").and_then(Json::as_str).unwrap_or("");
                let p = params.get("params").cloned().unwrap_or(json!({}));
                self.call(
                    &target,
                    "query",
                    json!({ "method": m, "params": p }),
                    signing,
                )
            }
            "agent" => self.ask_agent(params, signing),
            "sign" => {
                let drafts = params
                    .get("drafts")
                    .and_then(Json::as_array)
                    .cloned()
                    .unwrap_or_default();
                self.sign_drafts(plugin, d, &drafts, signing)
            }
            "kv-get" | "kv-set" => {
                let path = self
                    .store
                    .local_dir()?
                    .join("plugins")
                    .join(format!("{plugin}.json"));
                let mut kv: serde_json::Map<String, Json> = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok())
                    .unwrap_or_default();
                let key = params
                    .get("key")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string();
                if method == "kv-get" {
                    return Ok(kv.get(&key).cloned().unwrap_or(Json::Null));
                }
                kv.insert(key, params.get("value").cloned().unwrap_or(Json::Null));
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(&path, Json::Object(kv).to_string())?;
                Ok(Json::Bool(true))
            }
            "resolve-signal" => self.resolve_signal(params),
            "event-info" => {
                // Who signed an event of any kind, and whether that grant holds an action.
                let state = self.load()?;
                let given = params.get("id").and_then(Json::as_str).unwrap_or("");
                let Ok(id) = state.event_by_prefix(given) else {
                    return Ok(Json::Null);
                };
                let Some(l) = state.event(&id) else {
                    return Ok(Json::Null);
                };
                let action = params.get("action").and_then(Json::as_str).unwrap_or("");
                let holds = !action.is_empty()
                    && state
                        .caps_of(&l.event.under)
                        .iter()
                        .any(|c| c.holds(action, &commons));
                // For a share, the ids of the obligations its proposals carry: those every share on its
                // grant's path lists, from the seat down, as the kernel reads them (kernel version 3, P409).
                let obligations: Vec<String> = match &l.event.body {
                    kernel::Body::Share(_) => state.carries(&id).iter().map(hex::digest).collect(),
                    _ => Vec::new(),
                };
                Ok(json!({
                    "id": hex::digest(&id), "kind": l.event.kind, "grant": hex::digest(&l.event.under),
                    "seat": state.who(&l.event.under), "share": state.is_share(&l.event.under),
                    "holds": holds, "obligations": obligations,
                }))
            }
            "obligation-id" => {
                // The id an obligation definition has on a commons, as an `obligation` draft takes it.
                let def = params.get("obligation").cloned().unwrap_or(Json::Null);
                let (value, _) = obligation_t(&commons, &def).value()?;
                let ob = kernel::Obligation::read(value)
                    .ok_or_else(|| Error::new("that definition breaks formats §8"))?;
                Ok(json!({ "id": hex::digest(&ob.id) }))
            }
            "may" => {
                // Whether the signer holds an action on a commons, over every name or the ones given:
                // so a hook drafts only what its signer can sign.
                let state = self.load()?;
                let Ok(me) = self.signer(&state, signing) else {
                    return Ok(json!({ "may": false }));
                };
                let action = params.get("action").and_then(Json::as_str).unwrap_or("");
                let names: Vec<Vec<u8>> = params
                    .get("names")
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Json::as_str)
                            .map(|n| n.as_bytes().to_vec())
                            .collect()
                    })
                    .unwrap_or_default();
                let may = if names.is_empty() {
                    me.caps
                        .iter()
                        .any(|c| c.holds(action, &commons) && c.names.is_all())
                } else {
                    me.may_all(action, &commons, &names)
                };
                Ok(json!({
                    "may": may, "seat": me.seat, "share": state.is_share(&me.grant),
                    "key": me.key.public_text().ok(), "grant": hex::digest(&me.grant),
                }))
            }
            other => Err(Error::new(format!("the core has no `{other}` for plugins"))),
        }
    }

    /// An agent plugin's method, for the plugin that runs sessions (`docs/plugins.md` §8a): the core
    /// knows no agent, only that the plugin named declares the `agent` role.
    fn ask_agent(&mut self, params: &Json, signing: &Signing) -> Result<Json> {
        let target = params
            .get("plugin")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        if !self.installed(&target) {
            return Err(Error::new(format!(
                "no agent plugin `{target}`: install `ratchet-{target}` on the PATH, or name it in [plugins]"
            )));
        }
        if !self.describe(&target)?.is("agent") {
            return Err(Error::new(format!(
                "plugin `{target}` isn't an agent: its describe lacks the `agent` role"
            )));
        }
        let m = params.get("method").and_then(Json::as_str).unwrap_or("");
        let p = params.get("params").cloned().unwrap_or(json!({}));
        self.call(
            &target,
            "agent",
            json!({ "method": m, "params": p }),
            signing,
        )
    }

    fn ask_status(&mut self, commons: &str, params: &Json) -> Result<Json> {
        let state = self.load()?;
        let view = state.view()?;
        let chain = state.chain(&view, commons)?;
        let id = if let Some(p) = params.get("proposal").and_then(Json::as_str) {
            state.by_id(commons, p)?
        } else if let Some(r) = params.get("revision").and_then(Json::as_str) {
            match self.root_of(commons, r)? {
                Some((canonical, root, _)) => state
                    .proposals_for_root(&chain, commons, &root, Some(&canonical))
                    .into_iter()
                    .next(),
                None => None,
            }
        } else {
            None
        };
        match id {
            Some(id) => {
                Ok(crate::onto::summary(&self.toml, &state, &view, &chain, commons, &id)?.json())
            }
            None => Ok(Json::Null),
        }
    }

    // ---- domains

    /// The domain plugin a commons names.
    pub(crate) fn domain_of(&self, commons: &str) -> Result<String> {
        self.toml
            .commons
            .get(commons)
            .and_then(|c| c.domain.clone())
            .ok_or_else(|| {
                Error::new(format!(
                    "`{commons}` names no domain in {FILE} (`domain = \"git\"`): nothing can say what its versions are"
                ))
            })
    }

    /// Asks a commons' domain.
    pub(crate) fn domain(&mut self, commons: &str, method: &str, params: Json) -> Result<Json> {
        let name = self.domain_of(commons)?;
        let d = self.describe(&name)?;
        if !d.is("domain") {
            return Err(Error::new(format!("`{name}` isn't a domain plugin")));
        }
        let settings = self.toml.commons_settings(commons);
        let remote = self.toml.remote();
        self.call(
            &name,
            "domain",
            json!({ "method": method, "params": params, "commons": commons, "settings": settings, "remote": remote }),
            &Signing::User,
        )
    }

    /// A revision's canonical name, root and manifest, from its domain; none if it has no such revision.
    pub(crate) fn root_of(&mut self, commons: &str, revision: &str) -> Result<Option<Found>> {
        let key = (commons.to_string(), revision.to_string());
        if let Some(found) = self.roots.get(&key) {
            return Ok(found.clone());
        }
        let answer = self.domain(commons, "manifest", json!({ "revision": revision }))?;
        let found = match answer.get("revision").and_then(Json::as_str) {
            None => None,
            Some(canonical) => {
                let m = state::manifest_of(answer.get("entries").unwrap_or(&Json::Null))?;
                Some((canonical.to_string(), m.root(Root::Full), m))
            }
        };
        self.roots.insert(key, found.clone());
        Ok(found)
    }

    /// A proposal named by id, or by a revision its domain knows.
    pub(crate) fn resolve(
        &mut self,
        state: &State,
        chain: &[BlockInfo],
        commons: &str,
        given: &str,
    ) -> Result<(Digest, Option<String>)> {
        if let Some(id) = state.by_id(commons, given)? {
            return Ok((id, None));
        }
        let (canonical, root, _) = self.root_of(commons, given)?.ok_or_else(|| {
            Error::new(format!(
                "`{given}` is neither a proposal's id nor a revision `{commons}`'s domain knows"
            ))
        })?;
        let found = state.proposals_for_root(chain, commons, &root, Some(&canonical));
        found
            .first()
            .map(|p| (*p, Some(canonical.clone())))
            .ok_or_else(|| {
                Error::new(format!(
                    "no proposal proposes the tree of {} yet: run `ratchet propose {given}`",
                    state::short_rev(&canonical)
                ))
            })
    }

    /// The revision a proposal was made from, confirmed by its domain.
    pub(crate) fn confirmed(
        &mut self,
        state: &State,
        chain: &[BlockInfo],
        commons: &str,
        p: &Digest,
    ) -> Option<String> {
        let mut roots: BTreeMap<String, Option<Digest>> = BTreeMap::new();
        for (r, _) in state.revisions_of(p) {
            let root = self
                .root_of(commons, &r)
                .ok()
                .flatten()
                .map(|(_, root, _)| root);
            roots.insert(r, root);
        }
        state.confirmed(chain, p, &mut |r| roots.get(r).copied().flatten())
    }

    // ---- drafts

    /// What holds a source's key: its variable's or file's key, or the signer that file names.
    fn source_key(&self, name: &str, source: &SourceT) -> Result<Box<dyn KeyHolder>> {
        if let Some(var) = &source.key_env {
            let text = self.ctx.env.var(var).ok_or_else(|| {
                Error::new(format!(
                    "source `{name}` keeps its key in {var}, which isn't set"
                ))
            })?;
            return keys::from_text(&self.ctx.env, text, name);
        }
        if let Some(file) = &source.key_file {
            let path = Path::new(file);
            let path = if path.is_absolute() {
                path.to_path_buf()
            } else {
                self.root.join(path)
            };
            return keys::from_text(&self.ctx.env, &std::fs::read_to_string(&path)?, name);
        }
        Err(Error::new(format!(
            "source `{name}` has neither `key_env` nor `key_file`"
        )))
    }

    /// The grant that signs for a plugin.
    fn signer(&self, state: &State, signing: &Signing) -> Result<Me> {
        match signing {
            Signing::User => self.me(state),
            Signing::Source(name) => {
                let source = self
                    .toml
                    .source
                    .get(name)
                    .ok_or_else(|| Error::new(format!("no [source.{name}]")))?;
                let me = Me::find(state, self.source_key(name, source)?)?;
                if me.seat != source.seat || state.is_share(&me.grant) {
                    return Err(Error::new(format!(
                        "source `{name}`'s key holds `{}`, not its seat `{}`",
                        me.seat, source.seat
                    )));
                }
                Ok(me)
            }
        }
    }

    /// Where a kind is defined: the emitter itself, the plugin named by its namespace, or a process
    /// plugin, among those this repository names.
    pub(crate) fn kind_def(&mut self, emitter: &str, kind: &str) -> Result<(String, KindDef)> {
        let mut candidates = vec![emitter.to_string()];
        if let Some((ns, _)) = kind.split_once('.') {
            candidates.push(ns.to_string());
        } else {
            candidates.push(kind.to_string());
        }
        candidates.extend(self.toml.plugins.keys().cloned());
        let mut found: Vec<(String, KindDef)> = Vec::new();
        let mut seen = BTreeSet::new();
        for c in candidates {
            if !seen.insert(c.clone()) || !self.installed(&c) {
                continue;
            }
            if let Ok(d) = self.describe(&c)
                && let Some(k) = d.kinds.iter().find(|k| k.name == kind)
            {
                found.push((c, k.clone()));
            }
        }
        match found.len() {
            0 => Err(Error::new(format!(
                "no plugin here defines the kind `{kind}`"
            ))),
            1 => found.pop().ok_or_else(|| Error::new("unreachable")),
            _ => Err(Error::new(format!(
                "two plugins define `{kind}`: {}. Remove one",
                found
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }

    /// Whether readers should trust an event of a kind by a grant. `source` kinds: only from a seat of
    /// a `[source.*]` that lists the kind. Others: any seat of the ledger, or a share under one, but a
    /// source's seat.
    pub(crate) fn trusted(
        &self,
        state: &State,
        kind: &str,
        def: Option<&KindDef>,
        grant: &Digest,
    ) -> bool {
        let seat = state.who(grant);
        let sources: Vec<&SourceT> = self.toml.source.values().collect();
        let source_kind = def.and_then(|k| k.trust.as_deref()) == Some("source")
            || sources.iter().any(|s| s.kinds.iter().any(|k| k == kind));
        if source_kind {
            return !state.is_share(grant)
                && sources
                    .iter()
                    .any(|s| s.seat == seat && s.kinds.iter().any(|k| k == kind));
        }
        state.seat_of(grant).is_some() && !sources.iter().any(|s| s.seat == seat)
    }

    /// Checks drafts against the constitution and their kinds' schemas, shows them, and signs them.
    pub(crate) fn sign_drafts(
        &mut self,
        plugin: &str,
        d: &Describe,
        drafts: &[Json],
        signing: &Signing,
    ) -> Result<Json> {
        let state = self.load()?;
        let me = self.signer(&state, signing).map_err(|e| {
            Error::new(format!(
                "`{plugin}` asked to sign, and nothing was signed: {e}"
            ))
        })?;
        let commons = self.toml.default_commons();
        let source = match signing {
            Signing::Source(name) => self.toml.source.get(name).cloned(),
            Signing::User => None,
        };
        let mut plan: Vec<Planned> = Vec::new();
        for (i, draft) in drafts.iter().enumerate() {
            let kind = draft
                .get("kind")
                .and_then(Json::as_str)
                .ok_or_else(|| Error::new(format!("draft {i} from `{plugin}` has no kind")))?
                .to_string();
            let refuse =
                |why: String| Error::new(format!("refused `{plugin}`'s draft of `{kind}`: {why}"));
            if kind == "obligation" {
                if source.is_some() {
                    return Err(refuse(
                        "a source signs only the kinds its section lists".into(),
                    ));
                }
                plan.push(Planned::Oblige(draft.clone()));
                continue;
            }
            if kind == "ruling" {
                plan.push(Planned::Ruling(
                    ruling_draft(plugin, d, draft, &me, &state, &commons, source.is_some())?,
                    draft.clone(),
                ));
                continue;
            }
            if kind == "evidence" || kind == "share" {
                if source.is_some() {
                    return Err(refuse(
                        "a source signs only the kinds its section lists".into(),
                    ));
                }
                plan.push(Planned::Intent(kind, draft.clone()));
                continue;
            }
            if !d.emits.contains(&kind) && !d.kinds.iter().any(|k| k.name == kind) {
                return Err(refuse(format!(
                    "`{plugin}` doesn't declare that it emits it"
                )));
            }
            let (_, def) = self.kind_def(plugin, &kind).map_err(|e| refuse(e.0))?;
            let body = draft.get("body").cloned().unwrap_or(json!({}));
            let opted = |flag: &str| {
                source
                    .as_ref()
                    .is_some_and(|s| flag == "store_content" && s.store_content == Some(true))
            };
            // `$draft:N` stands for an id not known yet: check the schema with a placeholder id.
            let probe = substitute(&body, &|_| Some("0".repeat(66)));
            schema::check(&def.schema, &probe, &opted).map_err(refuse)?;
            if let Some(action) = &def.requires
                && !me.may(action, &commons)
            {
                return Err(refuse(format!(
                    "`{}` doesn't hold `{action}` on `{commons}`",
                    me.label(&state)
                )));
            }
            if let Some(s) = &source
                && !s.kinds.contains(&kind)
            {
                return Err(refuse(format!(
                    "source `{}` may emit only {:?} ([source] kinds)",
                    s.seat, s.kinds
                )));
            }
            let dedupe: Vec<String> = draft
                .get("dedupe")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            if !dedupe.is_empty() {
                let same = state.domain(&kind).into_iter().find(|(l, b)| {
                    state.who(&l.event.under) == me.seat
                        && dedupe.iter().all(|f| b.get(f) == body.get(f))
                });
                if let Some((l, _)) = same {
                    plan.push(Planned::Have(l.id));
                    continue;
                }
            }
            let refs: Vec<Digest> = draft
                .get("refs")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .filter_map(|r| state.event_by_prefix(r).ok())
                        .collect()
                })
                .unwrap_or_default();
            plan.push(Planned::Kind(kind, body, refs));
        }
        // A share's own refusals (P368) come after every draft's capability, so a seat that may not make the
        // whole is told what it lacks first, as before shares listed checks.
        let mut notes = Vec::new();
        for p in &plan {
            if let Planned::Intent(kind, draft) = p
                && kind == "share"
            {
                let (_, beside) = share_refusal(&state, &me, draft).map_err(|e| {
                    Error::new(format!("refused `{plugin}`'s draft of `share`: {}", e.0))
                })?;
                notes.extend(beside);
            }
        }
        for note in notes {
            self.say(note)?;
        }
        drop(state);
        // A share for a key this machine holds names the seat it speaks for on this ledger, where nothing has
        // (P439): set before the share is published, so readying never fails after it is; where the seats
        // file can't be read or written, the share is published anyway and a note says how to set it (P448).
        let ledger = self.load()?.lid();
        // Each key whose seat this ready set, by name, with the ready's mark on its line (P457).
        let mut set_here: Vec<(kernel::PublicKey, String, String)> = Vec::new();
        let mut unset_notes: Vec<String> = Vec::new();
        // Whether this ready notes its own share as one from a seat the key doesn't speak for (P449).
        let mut noted_here = false;
        for p in &plan {
            if let Planned::Intent(kind, draft) = p
                && kind == "share"
                && let Some(text) = draft.get("key").and_then(Json::as_str)
                && let Ok(key) = keys::parse_public(text)
            {
                let held = keys::held_as(&self.ctx.env, &key);
                let Some(name) = held.first() else {
                    match keys::seat_of(&self.ctx.env, &ledger, &key, false) {
                        Ok(Some((seat, _))) if seat != me.seat => {
                            noted_here = true;
                            self.say(format!(
                                "note: key {text} speaks for seat `{seat}` on this ledger, on this machine (its \
                                 seat setting), so its work here never goes under this share from `{}` \
                                 (decisions P439)",
                                me.seat
                            ))?;
                        }
                        _ => {}
                    }
                    continue;
                };
                let cant = |why: &str| {
                    format!(
                        "note: key `{name}` ({text}), held here, should speak for seat `{}` on this ledger, but \
                         its seat couldn't be set: {why}. The share is published; once the file is fixed, `ratchet \
                         key seat {} --name {name}` here sets it (decisions P439, P448)",
                        me.seat, me.seat
                    )
                };
                match keys::seat_of(&self.ctx.env, &ledger, &key, false) {
                    Ok(None) => {
                        match keys::set_seat_for_ready(&self.ctx.env, &ledger, &key, &me.seat) {
                            Ok((at, token)) => {
                                set_here.push((key, name.clone(), token));
                                self.say(format!(
                                "note: key `{name}` ({text}), held here, speaks for seat `{}` on this ledger, on \
                                 this machine, now (set in {}): the client signs its work here only under its \
                                 shares from `{}`, and a share from another seat never takes it (decisions P439)",
                                me.seat,
                                at.display(),
                                me.seat
                            ))?;
                            }
                            Err(e) => unset_notes.push(cant(&e.0)),
                        }
                    }
                    Ok(Some((seat, _))) if seat != me.seat => {
                        noted_here = true;
                        self.say(format!(
                            "note: key {text} speaks for seat `{seat}` on this ledger, on this machine (its seat \
                             setting), so its work here never goes under this share from `{}` (decisions P439)",
                            me.seat
                        ))?;
                    }
                    // Set to this seat already: this ready relies on it, so another ready that set it and
                    // fails leaves it set (P457).
                    Ok(Some(_)) => {
                        let _ = keys::rely_on_seat(&self.ctx.env, &ledger, &key);
                    }
                    Err(e) => unset_notes.push(cant(&e.0)),
                }
            }
        }
        let label = {
            let state = self.load()?;
            me.label(&state)
        };
        for p in &plan {
            if let Planned::Kind(kind, body, _) | Planned::Intent(kind, body) = p {
                let shown: String = body.to_string().chars().take(400).collect();
                self.say(format!("signing {kind} for `{plugin}` as {label}: {shown}"))?;
            }
            if let Planned::Ruling(action, draft) = p {
                self.say(format!(
                    "signing {action} for `{plugin}` as {label}: proposal {}, {}",
                    draft.get("proposal").and_then(Json::as_str).unwrap_or(""),
                    draft.get("reason").and_then(Json::as_str).unwrap_or("")
                ))?;
            }
            if let Planned::Oblige(draft) = p {
                let shown: String = draft
                    .get("obligation")
                    .map(Json::to_string)
                    .unwrap_or_default()
                    .chars()
                    .take(400)
                    .collect();
                self.say(format!(
                    "signing obligation {} for `{plugin}` as {label}: {shown}",
                    draft.get("name").and_then(Json::as_str).unwrap_or("")
                ))?;
            }
        }
        let mut results: Vec<Json> = Vec::new();
        let to = self.target();
        let commons_for = commons.clone();
        let published = self.publish(&me, &to, |state, signer| {
            results.clear();
            let mut made: Vec<Digest> = Vec::new();
            let mut kept = Vec::new();
            for p in &plan {
                let id_of = |n: usize| made.get(n).map(hex::digest);
                match p {
                    Planned::Have(id) => {
                        made.push(*id);
                        results.push(json!({ "id": hex::digest(id), "skipped": true }));
                    }
                    Planned::Kind(kind, body, refs) => {
                        let body = substitute(body, &id_of);
                        let mut also = refs.clone();
                        also.extend(draft_refs(&body, &made));
                        let id = signer.sign(kind, json::to_cbor(&body)?, &also)?;
                        made.push(id);
                        results.push(json!({ "id": hex::digest(&id), "skipped": false }));
                    }
                    Planned::Oblige(draft) => {
                        let draft = substitute(draft, &id_of);
                        let o = obligation_body(state, &me, &draft)?;
                        if let Some(a) = state
                            .added_on(&o.proposal)
                            .into_iter()
                            .find(|a| a.obligation.id == o.id)
                        {
                            // Bound already: if by this grant, and its name doesn't count yet, it names it.
                            if let Some(name) = &o.name
                                && a.grant == me.grant
                                && state.name_of(&o.proposal, &o.id).is_none()
                            {
                                let named = json!({ "obligation": hex::digest(&o.id), "name": name, "about": o.about, "for": hex::digest(&a.event) });
                                signer.sign(state::NAME, json::to_cbor(&named)?, &[a.event])?;
                            }
                            made.push(a.event);
                            results.push(json!({ "id": hex::digest(&a.event), "skipped": true, "obligation": hex::digest(&o.id) }));
                            continue;
                        }
                        kept.extend(o.question);
                        let id = signer.sign("obligation", o.body, &[o.proposal])?;
                        if let Some(name) = &o.name {
                            let named = json!({ "obligation": hex::digest(&o.id), "name": name, "about": o.about, "for": hex::digest(&id) });
                            signer.sign(state::NAME, json::to_cbor(&named)?, &[id])?;
                        }
                        made.push(id);
                        results.push(json!({ "id": hex::digest(&id), "skipped": false, "obligation": hex::digest(&o.id) }));
                    }
                    Planned::Ruling(action, draft) => {
                        let draft = substitute(draft, &id_of);
                        let (body, on, reason) = ruling_body(state, action, &draft)?;
                        let id = signer.sign("ruling", body, &[on])?;
                        kept.push(reason);
                        made.push(id);
                        results.push(json!({ "id": hex::digest(&id), "skipped": false }));
                    }
                    Planned::Intent(kind, draft) => {
                        let draft = substitute(draft, &id_of);
                        let (body, detail, names) =
                            intent_body(state, &me, &commons_for, kind, &draft)?;
                        kept.extend(detail);
                        let id = signer.sign(kind, body, &[])?;
                        // A share's maker names the checks it lists, for the share, as an `obligation` event's
                        // signer does for its event (P364).
                        for named in &names {
                            let mut named = named.clone();
                            if let Some(o) = named.as_object_mut() {
                                o.insert("for".into(), json!(hex::digest(&id)));
                            }
                            signer.sign(state::NAME, json::to_cbor(&named)?, &[id])?;
                        }
                        made.push(id);
                        results.push(json!({ "id": hex::digest(&id), "skipped": false }));
                    }
                }
            }
            Ok(kept)
        });
        let ids = match published {
            Ok(ids) => ids,
            Err(e) => {
                // Nothing was published: each seat this ready set is taken back, where its line still names
                // it and nothing has written the line or relied on it since (P448, P457).
                for (key, name, token) in &set_here {
                    let seat = &me.seat;
                    let stays = |why: &str| {
                        format!(
                            "note: key `{name}`'s seat stays set to `{seat}` on this ledger, though nothing was \
                             published: {why}. `ratchet key seat --unset --name {name}` unsets it (decisions P457)"
                        )
                    };
                    let note = match keys::take_back_seat(&self.ctx.env, &ledger, key, seat, token)
                    {
                        Ok(keys::TakeBack::Taken) => format!(
                            "note: key `{name}`'s seat, `{seat}`, set by this ready, is taken back, as nothing was \
                             published (decisions P448, P457)"
                        ),
                        Ok(keys::TakeBack::Changed(now)) => format!(
                            "note: key `{name}`'s seat, set to `{seat}` by this ready, {} on this ledger now, set by \
                             another command since, and stays so (decisions P457)",
                            now.map_or_else(
                                || "names no seat".to_string(),
                                |s| format!("names `{s}`")
                            )
                        ),
                        Ok(keys::TakeBack::Relied) => stays(
                            "since this ready set it, another command wrote it or relied on it, as a ready \
                             publishing a share for the key under it does",
                        ),
                        Err(why) => stays(&format!(
                            "whether another command relied on it since can't be read ({})",
                            why.0
                        )),
                    };
                    let _ = self.say(note);
                }
                return Err(e);
            }
        };
        if noted_here {
            // Said above: no later command notes it again.
            let state = self.load()?;
            if let Err(e) = self.keep_noted(&state, &ids) {
                self.say(format!(
                    "note: {e}, so the next sync notes this share again (decisions P449)"
                ))?;
            }
        }
        for note in unset_notes {
            self.say(note)?;
        }
        Ok(Json::Array(results))
    }

    fn resolve_signal(&mut self, params: &Json) -> Result<Json> {
        let state = self.load()?;
        let given = params.get("signal").and_then(Json::as_str).unwrap_or("");
        let id = state.event_by_prefix(given)?;
        let l = state
            .event(&id)
            .ok_or_else(|| Error::new("no such signal"))?;
        let seat = state.who(&l.event.under);
        let Some((name, source)) = self.toml.source.iter().find(|(_, s)| s.seat == seat) else {
            return Ok(json!({ "resolved": false, "why": "no configured source signed it" }));
        };
        let (name, plugin) = (
            name.clone(),
            source.plugin.clone().unwrap_or_else(|| name.clone()),
        );
        let body = state
            .domain(&l.event.kind)
            .into_iter()
            .find(|(e, _)| e.id == id)
            .map(|(_, b)| b);
        let signal = event_json(&state, l, body.unwrap_or(Json::Null), true);
        drop(state);
        let d = self.describe(&plugin)?;
        if !d.is("source") {
            return Ok(json!({ "resolved": false, "why": format!("`{plugin}` isn't a source") }));
        }
        let proposal = params.get("proposal").cloned().unwrap_or(Json::Null);
        self.call(
            &plugin,
            "signal-resolved",
            json!({ "signal": signal, "proposal": proposal }),
            &Signing::Source(name),
        )
    }

    // ---- hooks

    /// The plugins hooks go to: those `[plugins]` names, in name order.
    fn hook_plugins(&self) -> Vec<String> {
        self.toml.plugins.keys().cloned().collect()
    }

    /// Whether any plugin wants a hook. One that can't be described might, so it counts.
    fn hooks_wanted(&mut self) -> bool {
        let names = self.hook_plugins();
        names.iter().any(|n| {
            self.describe(n)
                .map_or(true, |d| d.hooks.iter().any(|h| h != "before-propose"))
        })
    }

    pub(crate) fn snapshot(&mut self) -> Option<Snapshot> {
        self.snapshot_at(None)
    }

    /// What hooks compare against, at a version of the store (the local one if none).
    pub(crate) fn snapshot_at(&mut self, at: Option<&str>) -> Option<Snapshot> {
        if !self.hooks_wanted() {
            return None;
        }
        let state = self.state_at(at).ok()?;
        let view = state.view().ok()?;
        let mut words = BTreeMap::new();
        for commons in state.charter.commons.clone() {
            let Ok(chain) = state.chain(&view, &commons) else {
                continue;
            };
            for (id, _, _) in state.proposals(&commons) {
                if let Ok(s) = Summary::of(&state, &view, &chain, &commons, &id) {
                    words.insert(id, (commons.clone(), s.word().to_string()));
                }
            }
        }
        let mut signals = BTreeSet::new();
        let kinds: BTreeSet<String> = self
            .toml
            .source
            .values()
            .flat_map(|s| s.kinds.clone())
            .collect();
        for kind in &kinds {
            for (l, _) in state.domain(kind) {
                if self.trusted(&state, kind, None, &l.event.under) {
                    signals.insert(l.id);
                }
            }
        }
        Some(Snapshot { words, signals })
    }

    /// Fires hooks for what changed since `before`: `after-land`, `status-changed`, `signal-added`, then
    /// `after-sync`. A hook plugin that is missing or fails is reported and passed over.
    pub(crate) fn fire(
        &mut self,
        before: Option<Snapshot>,
        landed: Option<Json>,
        synced: Option<Json>,
    ) -> Result<()> {
        let Some(before) = before else { return Ok(()) };
        let Some(after) = self.snapshot() else {
            return Ok(());
        };
        let mut calls: Vec<(&str, Json)> = Vec::new();
        if let Some(l) = landed {
            calls.push(("after-land", l));
        }
        let state = self.load()?;
        let view = state.view()?;
        for (id, (commons, word)) in &after.words {
            let from = before.words.get(id).map(|(_, w)| w.as_str());
            if from != Some(word.as_str()) {
                let chain = state.chain(&view, commons)?;
                let s = crate::onto::summary(&self.toml, &state, &view, &chain, commons, id)?;
                calls.push((
                    "status-changed",
                    json!({ "proposal": s.json(), "from": from, "to": word }),
                ));
            }
        }
        for id in after.signals.difference(&before.signals) {
            if let Some(l) = state.event(id) {
                let body = state
                    .domain(&l.event.kind)
                    .into_iter()
                    .find(|(e, _)| e.id == *id)
                    .map(|(_, b)| b);
                calls.push((
                    "signal-added",
                    json!({ "event": event_json(&state, l, body.unwrap_or(Json::Null), true) }),
                ));
            }
        }
        drop(view);
        drop(state);
        if let Some(s) = synced {
            calls.push(("after-sync", s));
        }
        calls.sort_by_key(|(h, _)| HOOKS.iter().position(|x| x == h));
        let plugins = self.hook_plugins();
        for (hook, data) in calls {
            for name in &plugins {
                match self.describe(name) {
                    Ok(d) if d.wants(hook) => {
                        if let Err(e) = self.call(
                            name,
                            "hook",
                            json!({ "hook": hook, "data": data }),
                            &Signing::User,
                        ) {
                            self.say(format!("warning: hook {hook} of `{name}` failed: {e}"))?;
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        self.say(format!("warning: hook plugin `{name}` is unavailable: {e}"))?
                    }
                }
            }
        }
        Ok(())
    }
}

enum Planned {
    /// An event of a plugin's kind: kind, body, events it refers to.
    Kind(String, Json, Vec<Digest>),
    /// A kind the kernel knows, built by the core from what the plugin asked for.
    Intent(String, Json),
    /// Already there, by its dedupe key.
    Have(Digest),
    /// An obligation on one proposal, and its name: built by the core.
    Oblige(Json),
    /// A ruling a plugin asked for, `approve` or `veto` only: its action, and the draft.
    Ruling(String, Json),
}

/// An `obligation` event's body, built from a draft.
struct Obliged {
    body: Value,
    id: Digest,
    proposal: Digest,
    question: client::constitution::Kept,
    name: Option<String>,
    about: String,
}

/// An obligation's table from a draft's definition, on a commons.
fn obligation_t(commons: &str, def: &Json) -> client::constitution::ObligationT {
    let s = |k: &str| def.get(k).and_then(Json::as_str).map(str::to_string);
    client::constitution::ObligationT {
        commons: commons.to_string(),
        names: s("names"),
        kinds: def
            .get("kinds")
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        by: s("by"),
        at_least: def.get("at_least").and_then(Json::as_i64),
        apart: s("apart"),
        question: s("question"),
        command: None,
        reads: None,
    }
}

/// Builds an `obligation` event from a draft: `proposal` (full id), `name` and `about` for people, and
/// `obligation`, as an `[obligation.*]` table has it but without `commons` (the proposal's) or
/// `command`. Its `question` is kept by digest; its text only with `keep_question`. The signer must
/// hold `oblige` over the whole region, as the kernel checks.
fn obligation_body(state: &State, me: &Me, draft: &Json) -> Result<Obliged> {
    let p = draft
        .get("proposal")
        .and_then(Json::as_str)
        .and_then(hex::parse_digest)
        .ok_or_else(|| Error::new("an obligation draft names its proposal by full id"))?;
    let (proposal, _) = state
        .proposal(&p)
        .ok_or_else(|| Error::new("an obligation draft names no proposal here"))?;
    let commons = String::from_utf8_lossy(&proposal.commons).into_owned();
    let def = draft
        .get("obligation")
        .cloned()
        .ok_or_else(|| Error::new("an obligation draft has its definition in `obligation`"))?;
    let t = obligation_t(&commons, &def);
    let (value, question) = t.value()?;
    let ob = kernel::Obligation::read(value.clone())
        .ok_or_else(|| Error::new("an obligation draft breaks formats §8"))?;
    if !me
        .caps
        .iter()
        .any(|c| c.holds("oblige", &commons) && c.names.covers(&ob.region.names))
    {
        return Err(Error::new(format!(
            "`{}` doesn't hold `oblige` on `{commons}` over the obligation's names",
            me.seat
        )));
    }
    let keep = def.get("keep_question").and_then(Json::as_bool) == Some(true);
    let name = draft
        .get("name")
        .and_then(Json::as_str)
        .filter(|n| !n.is_empty())
        .map(|n| n.chars().take(40).collect());
    let about: String = draft
        .get("about")
        .and_then(Json::as_str)
        .unwrap_or("")
        .chars()
        .take(140)
        .collect();
    Ok(Obliged {
        body: client::constitution::fields([(0, p.value()), (1, value)]),
        id: ob.id,
        proposal: p,
        question: if keep {
            question.into_iter().collect()
        } else {
            Vec::new()
        },
        name,
        about,
    })
}

/// Replaces `"$draft:N"` strings with the ids `id_of` gives.
fn substitute(v: &Json, id_of: &dyn Fn(usize) -> Option<String>) -> Json {
    match v {
        Json::String(s) => match s
            .strip_prefix("$draft:")
            .and_then(|n| n.parse().ok())
            .and_then(id_of)
        {
            Some(id) => Json::String(id),
            None => v.clone(),
        },
        Json::Array(a) => Json::Array(a.iter().map(|x| substitute(x, id_of)).collect()),
        Json::Object(o) => Json::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), substitute(x, id_of)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Events made earlier in the same call that a body names, so the new event reaches them.
fn draft_refs(body: &Json, made: &[Digest]) -> Vec<Digest> {
    let text = body.to_string();
    made.iter()
        .filter(|d| text.contains(&hex::digest(d)))
        .copied()
        .collect()
}

/// An event as plugins see it.
pub(crate) fn event_json(
    state: &State,
    l: &client::state::Loaded,
    body: Json,
    trusted: bool,
) -> Json {
    json!({
        "id": hex::digest(&l.id),
        "short": hex::short(&l.id),
        "kind": l.event.kind,
        "seat": state.who(&l.event.under),
        "grant": hex::digest(&l.event.under),
        "share": state.is_share(&l.event.under),
        "time": l.time,
        "seen": l.event.seen.iter().map(hex::digest).collect::<Vec<_>>(),
        "body": body,
        "trusted": trusted,
    })
}

pub(crate) use client::copies::DETAIL;

/// Whether a plugin may have a ruling signed, and which: only `approve` or `veto`, only by a plugin that
/// declares it emits `ruling/<action>`, never with a source's key, and only where the signer holds
/// `rule/<action>`. A ruling decides, so the core asks this much more than of a plugin's own kinds; the
/// signer, where one holds the key, asks its person too when its policy says to.
fn ruling_draft(
    plugin: &str,
    d: &Describe,
    draft: &Json,
    me: &Me,
    state: &State,
    commons: &str,
    from_source: bool,
) -> Result<String> {
    let refuse = |why: String| Error::new(format!("refused `{plugin}`'s draft of a ruling: {why}"));
    let action = draft.get("action").and_then(Json::as_str).unwrap_or("");
    if !matches!(action, "approve" | "veto") {
        return Err(refuse(format!(
            "a plugin may draft `approve` or `veto`, not `{action}`"
        )));
    }
    if from_source {
        return Err(refuse("a source never rules".into()));
    }
    if !d.emits.iter().any(|e| *e == format!("ruling/{action}")) {
        return Err(refuse(format!(
            "`{plugin}` doesn't declare that it emits `ruling/{action}`"
        )));
    }
    if !me.may(&format!("rule/{action}"), commons) {
        return Err(refuse(format!(
            "`{}` may not {action} on `{commons}`",
            me.label(state)
        )));
    }
    Ok(action.to_string())
}

/// A ruling's body from a plugin's draft: the action on the proposal it names by full id, and its
/// reason, kept as a detail.
fn ruling_body(
    state: &State,
    action: &str,
    draft: &Json,
) -> Result<(Value, Digest, (Digest, Vec<u8>))> {
    let p = draft
        .get("proposal")
        .and_then(Json::as_str)
        .and_then(hex::parse_digest)
        .ok_or_else(|| Error::new("a ruling draft names its proposal by full id"))?;
    if state.proposal(&p).is_none() {
        return Err(Error::new(format!(
            "a ruling draft names {}, which is no proposal here",
            hex::short(&p)
        )));
    }
    let text = draft
        .get("reason")
        .and_then(Json::as_str)
        .unwrap_or("")
        .as_bytes()
        .to_vec();
    let rd = Digest::of(client::copies::REASON, &text);
    let body = client::constitution::fields([
        (0, Value::Bytes(action.as_bytes().to_vec())),
        (1, Value::Array(vec![Value::Int(0), p.value()])),
        (2, rd.value()),
    ]);
    Ok((body, p, (rd, text)))
}

/// The most an evidence draft's `extra` may hold, as JSON: it goes in the detail every clone keeps.
const EXTRA_MAX: usize = 8 * 1024;

/// A kernel kind's body from what a plugin asked for: `evidence` or `share`.
fn intent_body(
    state: &State,
    me: &Me,
    commons: &str,
    kind: &str,
    draft: &Json,
) -> Result<(Value, client::constitution::Kept, Vec<Json>)> {
    let s = |k: &str| draft.get(k).and_then(Json::as_str);
    match kind {
        "evidence" => {
            let ob_name = s("obligation")
                .ok_or_else(|| Error::new("an evidence draft names its obligation"))?;
            let on = s("proposal").and_then(hex::parse_digest);
            let ob = state
                .obligation_on(on.as_ref(), ob_name)
                .ok_or_else(|| Error::new(format!("no obligation `{ob_name}`")))?;
            let kind = ob
                .kinds
                .iter()
                .map(|k| String::from_utf8_lossy(k).into_owned())
                .find(|k| me.may(&format!("evidence/{k}"), commons))
                .ok_or_else(|| {
                    Error::new(format!(
                        "`{}` may give none of the kinds `{ob_name}` takes",
                        me.seat
                    ))
                })?;
            let p = s("proposal")
                .and_then(hex::parse_digest)
                .ok_or_else(|| Error::new("an evidence draft names its proposal by full id"))?;
            let result = match s("result") {
                Some("pass") => 0,
                Some("fail") => 1,
                Some("unable") => 2,
                _ => {
                    return Err(Error::new(
                        "an evidence draft's result is pass, fail or unable",
                    ));
                }
            };
            let patterns: Vec<String> = draft
                .get("reads")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let reads = reads_of(&patterns)?;
            if !reads.is_empty() && !me.may(&format!("narrow/{kind}"), commons) {
                return Err(Error::new(format!(
                    "`{}` may not narrow `{kind}` evidence on `{commons}`",
                    me.seat
                )));
            }
            let mut detail = json!({ "recorded": s("result"), "note": s("note"), "reason": s("reason"), "revision": s("revision"), "reads": patterns });
            // What a plugin adds to the detail, as a live check's attempts and its artifacts' links:
            // an object, kept beside the core's fields under `extra`, and small.
            if let Some(extra) = draft.get("extra").filter(|e| !e.is_null()) {
                if !extra.is_object() || extra.to_string().len() > EXTRA_MAX {
                    return Err(Error::new(format!(
                        "an evidence draft's `extra` is an object of at most {EXTRA_MAX} bytes"
                    )));
                }
                if let Some(o) = detail.as_object_mut() {
                    o.insert("extra".into(), extra.clone());
                }
            }
            let (body, kept) =
                evidence_body(state, commons, &p, ob.id, result, &kind, &detail, &reads)?;
            Ok((body, kept, Vec::new()))
        }
        "share" => {
            let (on, _) = share_refusal(state, me, draft)?;
            let key = client::keys::parse_public(
                s("key").ok_or_else(|| Error::new("a share draft names a key"))?,
            )?;
            let caps = draft_caps(draft)?;
            let mut parts = vec![
                (0, key.value()),
                (1, Value::Array(caps)),
                (2, Value::Bool(false)),
            ];
            if let Some(n) = draft.get("max_events").and_then(Json::as_i64) {
                parts.push((
                    3,
                    Value::Array(vec![Value::Array(vec![Value::Int(1), Value::Int(n)])]),
                ));
            }
            let (mut kept, mut names) = (Vec::new(), Vec::new());
            // On the commons its capabilities name, whatever the command's default (P356).
            if let Some(on) = on {
                let (listed, k, n) = share_obligations(&on, draft)?;
                (kept, names) = (k, n);
                parts.push((4, Value::Array(listed)));
            }
            Ok((client::constitution::fields(parts), kept, names))
        }
        other => Err(Error::new(format!("no draft of `{other}`"))),
    }
}

/// A share draft's capabilities, each `"action commons names"`.
fn draft_caps(draft: &Json) -> Result<Vec<Value>> {
    draft
        .get("caps")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(client::rules::cap)
                .collect()
        })
        .unwrap_or_else(|| Ok(Vec::new()))
}

/// Whether a share draft lists obligations.
fn listing(draft: &Json) -> bool {
    draft
        .get("obligations")
        .and_then(Json::as_array)
        .is_some_and(|a| !a.is_empty())
}

/// Refuses a share draft, at plan time and again at signing, at the first check that fails, in one order
/// (plugins §5, P368): the signer may share; for one listing obligations, version 3 or more is in force
/// (P288, O102), this build implements it (P360), its capabilities name one commons (P356), and each
/// definition it lists reads (P402); then it names some capability at all; then its key holds no live
/// share with events left carrying a check this one's path wouldn't (P413). Gives the commons its
/// obligations are defined on, for one listing them, and what to say of the key's other shares beside it.
fn share_refusal(state: &State, me: &Me, draft: &Json) -> Result<(Option<String>, Vec<String>)> {
    if !me.may_share {
        return Err(Error::new(format!(
            "`{}` may not share: its grant's may-share flag isn't set, or it has a `max-events` ending, or it \
             is 16 shares deep, and a share it made would cover nothing (formats §4, decisions P415)",
            me.seat
        )));
    }
    let caps = draft_caps(draft)?;
    let on = if listing(draft) {
        share_may_oblige(state)?;
        let on = share_commons(&caps)?;
        // Read each definition now, so a malformed one is refused before anything is shown as signing.
        share_obligations(&on, draft)?;
        Some(on)
    } else {
        None
    };
    if caps.is_empty() {
        return Err(Error::new("a share draft names its capabilities"));
    }
    let beside = key_beside(state, me, draft, on.as_deref())?;
    Ok((on, beside))
}

/// A proposal carries the checks on its own share's path and no other share's, and the client signs only
/// under a key's newest live share (P412). A new share names every live share of its key, and the newest that
/// were cut (P419, P426), so it is after each one its signer holds wherever it is admitted. So a share draft for a key holding a live share with events left
/// that carries a check this one's path wouldn't, the signer's path's checks and the draft's own, is refused:
/// the key's work would go under this one without that check, as a second `intent ready` for one agent key
/// did (R3-1 of K1's third round), or a share made under a seat beside a sub-share whose parent listed it
/// would (R4-1 of the fourth). One that carries every such check is signed, and what it leaves beside it is
/// said: an older share with events left stays live, and the key's newest, run out carrying checks this one
/// won't, is passed by, so work left for its intent carries none of them (P413).
fn key_beside(state: &State, me: &Me, draft: &Json, on: Option<&str>) -> Result<Vec<String>> {
    let Some(text) = draft.get("key").and_then(Json::as_str) else {
        return Ok(Vec::new());
    };
    let key = client::keys::parse_public(text)?;
    let mut carries: BTreeSet<Digest> = state.carries(&me.grant);
    if let Some(on) = on {
        let listed = share_obligations(on, draft)?.0;
        carries.extend(
            listed
                .into_iter()
                .filter_map(kernel::Obligation::read)
                .map(|o| o.id),
        );
    }
    let view = state.view()?;
    let seat = state.seat_of(&me.grant).unwrap_or(me.grant);
    let beside = state.beside(&view, &key, &carries, &seat);
    if let Some((other, missing)) = beside.blocks.first() {
        return Err(Error::new(format!(
            "the key holds share {}, {}, carrying check(s) {} this share wouldn't: the client signs only \
             under a key's newest live share, which this one, naming every live share of the key, would be, \
             so the work the key is doing would go under it and carry none of them. One key works one intent at a time: give this work a key of \
             its own; or let that share run out first, or revoke it, with `ratchet unshare` by a member above \
             it; or carry them in this share too, listing the same definitions, as making that share's \
             intent ready again does (decisions P399, P413, P420)",
            hex::short(&other.id),
            other.budget(),
            missing
                .iter()
                .map(hex::short)
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let mut notes = Vec::new();
    for (newest, missing) in &beside.gone {
        notes.push(format!(
            "note: the key's newest share, {}, {} carrying check(s) {} this share won't: the key's work \
             goes under this share from now on and carries none of them, so work left for that share's \
             intent needs a new share carrying them, and a member's sync says when a proposal is under this \
             one (decisions P413, P414, P421)",
            hex::short(&newest.id),
            if newest.live {
                "has run out"
            } else {
                CUT
            },
            missing.iter().map(hex::short).collect::<Vec<_>>().join(", ")
        ));
    }
    if !beside.others.is_empty() {
        let mut seats: Vec<String> = beside.others.iter().map(|s| state.who(&s.id)).collect();
        seats.sort();
        seats.dedup();
        notes.push(format!(
            "note: the key also holds share(s) {} from seat(s) {}, with events left: this share supersedes none \
             of them, as a share supersedes only its own seat's by naming them, so the key is split by seat \
             until each is revoked by its own seat, or the machine that runs the key names the seat it is for \
             with `ratchet key seat` (decisions P437, P439)",
            beside
                .others
                .iter()
                .map(|s| hex::short(&s.id))
                .collect::<Vec<_>>()
                .join(", "),
            seats.join(", ")
        ));
    }
    for other in &beside.stays {
        notes.push(format!(
            "note: the key's share {} stays live, {}, carrying {} of this share's {} check(s): the client \
             signs only under this one, the newest, and never falls back to it, and a member's sync says \
             when a proposal is under it (decisions P399, P412)",
            hex::short(&other.id),
            other.budget(),
            other.carries.len(),
            carries.len()
        ));
    }
    Ok(notes)
}

/// How a draft's note and a member's sync word a share that isn't live (P421).
const CUT: &str = "was cut, by an `unshare`, a charter's `ended/` entry or a block ending,";

/// The one commons a share's capabilities name, on which its obligations are defined (P356). A share
/// listing obligations whose capabilities span several commons, or every one, is refused: which commons
/// each check binds would be a guess, and one defined on a commons the share's proposals never touch binds
/// nothing. A capability with no commons names every one (formats §4), beside others or alone (P368).
fn share_commons(caps: &[Value]) -> Result<String> {
    let mut named: BTreeSet<Vec<u8>> = BTreeSet::new();
    for cap in caps {
        match cap {
            Value::Array(parts) => match parts.get(2) {
                Some(Value::Bytes(c)) => named.insert(c.clone()),
                _ => return Err(Error::new(EVERY_COMMONS)),
            },
            _ => return Err(Error::new(EVERY_COMMONS)),
        };
    }
    match named.into_iter().collect::<Vec<_>>().as_slice() {
        [one] => Ok(String::from_utf8_lossy(one).into_owned()),
        [] => Err(Error::new(
            "a share listing checks names one commons in its capabilities, and this names none: its \
             checks are defined on that commons (decisions P356)",
        )),
        _ => Err(Error::new(
            "a share listing checks names one commons in its capabilities: split it into one share per \
             commons, each with its own checks (decisions P356)",
        )),
    }
}

/// Why a share listing checks can't have a capability without a commons.
const EVERY_COMMONS: &str = "a share listing checks names one commons in its capabilities, not every \
    one: a capability without a commons names every one, and its checks are defined on that one commons \
    (decisions P356, P368)";

/// Refuses a share listing obligations unless the version in force reads them, 3 or more: under 1 or 2 a
/// share's list binds nothing (P288), on a ledger whose genesis lists no 3 it isn't even an event (P289);
/// and unless this build implements it, since under a version it lacks every judgment is held, so it can't
/// say they bind (P323, P360). Nothing signed claims to bind what the kernel ignores (O102).
fn share_may_oblige(state: &State) -> Result<()> {
    let version = state.kernel_version()?;
    let v3 = kernel::ledger::SHARE_OBLIGATIONS;
    if version < v3 {
        return Err(Error::new(format!(
            "kernel version {version} is in force here, under which a share's checks would bind nothing: \
             they bind from version {v3}. A charter's `kernel` entry puts {v3} in force if genesis lists it; \
             a ledger whose genesis versions (`kernel` in ratchet.toml's [ledger]) list no {v3} needs a new \
             ledger that does (decisions O102)"
        )));
    }
    if !kernel::ledger::IMPLEMENTED.contains(&version) {
        return Err(Error::new(format!(
            "kernel version {version} is in force here, which this build doesn't implement: it holds every \
             judgment there, so it can't freeze checks it could say bind. Update ratchet to a build that \
             implements {version} (decisions P360)"
        )));
    }
    Ok(())
}

/// A share draft's `obligations`, each `{ obligation, name, about }` with `obligation` as an obligation
/// draft has it, on the commons the draft is for: their values for key 4, each kept question's text, and
/// the `ratchet.name` bodies its maker signs for the named ones. None is standing: no draft field sets
/// `standing`, so this step refuses only a definition that breaks formats §8 (P284, P402).
fn share_obligations(
    commons: &str,
    draft: &Json,
) -> Result<(Vec<Value>, client::constitution::Kept, Vec<Json>)> {
    let (mut listed, mut kept, mut names) = (Vec::new(), Vec::new(), Vec::new());
    let items = draft
        .get("obligations")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    for item in &items {
        let def = item.get("obligation").ok_or_else(|| {
            Error::new("a share draft's obligation has its definition in `obligation`")
        })?;
        let (value, question) = obligation_t(commons, def).value()?;
        // Never standing: no draft field sets formats §8's 9, so the core builds none, and the kernel
        // refuses a share listing one (formats §4, P284, P402).
        let ob = kernel::Obligation::read(value.clone())
            .ok_or_else(|| Error::new("a share draft's obligation breaks formats §8"))?;
        if def.get("keep_question").and_then(Json::as_bool) == Some(true) {
            kept.extend(question);
        }
        if let Some(name) = item
            .get("name")
            .and_then(Json::as_str)
            .filter(|n| !n.is_empty())
        {
            let name: String = name.chars().take(40).collect();
            let about: String = item
                .get("about")
                .and_then(Json::as_str)
                .unwrap_or("")
                .chars()
                .take(140)
                .collect();
            names.push(json!({ "obligation": hex::digest(&ob.id), "name": name, "about": about }));
        }
        listed.push(value);
    }
    Ok((listed, kept, names))
}

/// What a run read, as name ranges, from name patterns (`src/*`, `README.md`, `a..b`): sorted, none
/// twice. Empty when it names nothing: then evidence is judged by everything.
pub(crate) fn reads_of(patterns: &[String]) -> Result<Vec<kernel::scope::Range>> {
    let mut out: Vec<kernel::scope::Range> = Vec::new();
    for p in patterns.iter().flat_map(|p| p.split(',')).map(str::trim) {
        if p.is_empty() {
            continue;
        }
        let (from, to) = client::rules::pattern(p)?;
        let r = kernel::scope::Range::new(from, to)
            .ok_or_else(|| Error::new(format!("`{p}` reads nothing")))?;
        if r.is_all() {
            return Ok(Vec::new());
        }
        if !out.contains(&r) {
            out.push(r);
        }
    }
    out.sort_by(|a, b| (a.from(), a.to()).cmp(&(b.from(), b.to())));
    if out.len() > 256 {
        return Err(Error::new(
            "at most 256 ranges a piece of evidence: name directories rather than files",
        ));
    }
    Ok(out)
}

/// An evidence body (formats §8): the full slice of the proposed version, or with `reads`, a slice of
/// each range it read, which a grant of `narrow/<kind>` lets it be judged by, so it carries to every
/// version where those ranges are the same.
#[allow(clippy::too_many_arguments, reason = "one body, every field of it")]
pub(crate) fn evidence_body(
    state: &State,
    commons: &str,
    p: &Digest,
    ob: Digest,
    result: i64,
    kind: &str,
    detail: &Json,
    reads: &[kernel::scope::Range],
) -> Result<(Value, client::constitution::Kept)> {
    let view = state.view()?;
    let chain = state.chain(&view, commons)?;
    let (proposal, _) = state
        .proposal(p)
        .ok_or_else(|| Error::new("the proposal is gone"))?;
    let (base, proposed) = state.proposed(&chain, proposal).ok_or_else(|| {
        Error::new("the proposal's base isn't on the chain: no version can be made")
    })?;
    let slices: Vec<Value> = if reads.is_empty() {
        vec![Value::Array(vec![
            Value::Null,
            Value::Bytes(Vec::new()),
            Value::Null,
            Value::Int(0),
            proposed.root(Root::Full).value(),
        ])]
    } else {
        reads
            .iter()
            .map(|r| {
                Value::Array(vec![
                    Value::Null,
                    Value::Bytes(r.from().to_vec()),
                    r.to().map_or(Value::Null, |t| Value::Bytes(t.to_vec())),
                    Value::Int(0),
                    proposed.restrict(r).root(Root::Full).value(),
                ])
            })
            .collect()
    };
    let bytes = serde_json::to_vec(detail).map_err(|e| Error::new(e.to_string()))?;
    let dd = Digest::of(DETAIL, &bytes);
    let body = client::constitution::fields([
        (0, ob.value()),
        (1, Value::Int(result)),
        (2, Value::Bytes(kind.as_bytes().to_vec())),
        (
            3,
            client::constitution::fields([(0, p.value()), (1, base.event.value())]),
        ),
        (4, Value::Array(slices)),
        (6, dd.value()),
    ]);
    Ok((body, vec![(dd, bytes)]))
}

/// Tells the user something about a load that changes no answer, as why it checked every signature: on
/// standard error, so no output a caller reads changes.
fn note(why: &str) {
    eprintln!("ratchet: note: {why}");
}

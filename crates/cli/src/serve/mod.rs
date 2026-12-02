//! `ratchet serve`: a daemon for one clone. It keeps the ledger moving between member machines with no
//! server of its own, and runs this machine's share of the work.
//!
//! - **Peers.** It listens (on a tailnet address, or any given one) and dials the peers it is given or
//!   finds on the tailnet. Each connection is encrypted and proves both ends hold a live member's key
//!   ([`peer`]). New events are announced to every peer as soon as they are stored, and every so often each
//!   pair compares a digest of what it holds and swaps what the other lacks.
//! - **What a peer sends** is kept only at its own path: an event whose digest is its path's and which the
//!   kernel admits on this machine's copy of the ledger (one that waits for events it refers to waits in the
//!   kernel, a while); a detail whose digest, under one of the purposes details are kept for, is its path's. Nothing
//!   already held is replaced.
//! - **Hooks.** What arrives from a peer fires the same hooks a `sync` does, so a plugin answers it at
//!   once: a binding of checks, a moved issue.
//! - **The git remote**, when there is one, is synced every so often, as `ratchet sync` does: the
//!   always-available copy, and where landings go.
//! - **Work slots.** How many of each `ratchet-work` action this machine runs at once ([`slots`]).
//! - **Status.** A lock held while it runs says whether it does; everything else it knows of itself is in
//!   `<git dir>/ratchet/serve/status.json`, rewritten every second: `ratchet serve status` reads both, and so
//!   can anything else that wants to show it.
//!
//! It is one thread that owns the store, a thread that accepts, and per connection a reader and a writer.
//! A command run beside it, as `ratchet approve`, writes the store as always; the daemon sees the store move
//! and announces it.

pub mod peer;
mod slots;
pub(crate) mod tailscale;

use crate::Ctx;
use crate::args::Args;
use crate::core::Core;
use client::keys::{self, Key};
use client::state::State;
use client::store::{self, GitRefs, Listing, Store};
use client::{Error, Result, hex, publish};
use kernel::{Body, Bounds, Digest, Ledger, Level, Offered};
use peer::{Ev, ITEM_LIMIT, Local, Writer};
use serde_json::{Value as Json, json};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, TryLockError};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The team's port when none is given.
pub(crate) const PORT: u16 = 7417;
/// The most bytes from peers waiting to be tried, in all and from one member's seat.
const PENDING_LIMIT: usize = 512 * 1024 * 1024;
const PER_PEER: usize = 64 * 1024 * 1024;
/// How many events may wait for the events they refer to, and for how long; a detail is kept back as long at
/// most for a copy that names it.
const HELD_LIMIT: usize = 10_000;
const HELD_FOR: Duration = Duration::from_secs(3600);
/// Copies of one event waiting at once, as an honest one beside a forged one: to be tried, from every connection,
/// with at most one from one account; and in the kernel.
const COPIES: usize = 3;
/// What the kernel keeps waiting for the events it refers to, by the seat of the member key that sent it
/// (formats §3, Waiting): one seat holds at most its share, `PER_PEER` of the charge and an eighth of the
/// copies; the oldest are kept, and what has waited `HELD_FOR` is released.
const WAITING: Bounds = Bounds {
    copies: COPIES,
    share: PENDING_LIMIT / PER_PEER,
    events: HELD_LIMIT,
    bytes: PENDING_LIMIT,
};
/// Charter blocks held for a version this kernel lacks that the daemon keeps in the store for one maker's seat,
/// counted from the store at each reload (P306, P318).
const HELD_PER_SEAT: usize = 16;
/// How long the items of one reply may keep coming before they are merged: a connection's batch waits until nothing
/// has been taken from it for `SETTLE`, or its first item has waited `HOLD`, so a reply is offered as one batch
/// (P315, P319).
const SETTLE: Duration = Duration::from_secs(2);
const HOLD: Duration = Duration::from_secs(30);
/// Connections from one member's key.
const PER_KEY: usize = 4;
/// Paths in one `list` message, and in all of a peer's list.
const LIST_PART: usize = 20_000;
const LIST_LIMIT: usize = 4_000_000;
/// The least time between two merges of what peers sent.
const MERGE_GAP: Duration = Duration::from_secs(1);
/// How often refused connections are reported.
const REFUSALS_EVERY: Duration = Duration::from_secs(60);
/// Paths one `want` may ask for.
const WANT_LIMIT: usize = 100_000;
/// The least time between two lists sent to one peer, and after a comparison that found nothing to swap.
const LIST_GAP: Duration = Duration::from_secs(10);
const QUIET: Duration = Duration::from_secs(300);
const TICK: Duration = Duration::from_millis(200);
const STATUS_EVERY: Duration = Duration::from_secs(1);
/// A status older than this, from a daemon that holds the lock, is from one that is busy.
const BUSY_MS: u64 = 10_000;
/// The purposes details are kept for: an evidence's detail, a ruling's reason, an obligation's question.
const DETAIL_PURPOSES: [&str; 3] = [
    crate::core::DETAIL,
    crate::commands::REASON,
    client::constitution::QUESTION,
];

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// `ratchet serve [status|stop]`.
pub(crate) fn run(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    match a.pos.first().map(String::as_str) {
        None => daemon(ctx, a),
        Some("status") => {
            a.take();
            status(ctx, a)
        }
        Some("stop") => {
            a.take();
            stop(ctx, a)
        }
        Some(other) => Err(Error::new(format!(
            "no `serve {other}`: `ratchet serve`, `serve status [--json]` or `serve stop`"
        ))),
    }
}

// ---- configuration

/// `[serve]` in `ratchet.toml`, then the environment, then flags: each later one wins.
struct Config {
    /// `tailscale`, or an address to listen on; none listens nowhere and only dials.
    listen: Option<String>,
    port: u16,
    /// Always dialed.
    peers: Vec<String>,
    /// Peers found on the tailnet, when set.
    tailnet: Option<tailscale::Filter>,
    tailscale: String,
    /// The git remote synced every `remote_every`.
    remote: Option<String>,
    remote_every: Duration,
    compare_every: Duration,
    discover_every: Duration,
    work: BTreeMap<String, usize>,
    work_every: Duration,
    /// Seconds a claim waits for peers' claims to arrive before it is read back, with no remote.
    settle: u64,
    stop_after: Option<Duration>,
}

fn strings(v: Option<&toml::Value>) -> Vec<String> {
    match v {
        Some(toml::Value::String(s)) => vec![s.clone()],
        Some(toml::Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn secs(table: Option<&toml::Table>, name: &str, default: u64) -> Duration {
    let n = table
        .and_then(|t| t.get(name))
        .and_then(toml::Value::as_integer)
        .and_then(|i| u64::try_from(i).ok())
        .unwrap_or(default);
    Duration::from_secs(n.max(1))
}

/// `review=2,respond=1`.
fn parse_work(text: &str) -> Result<BTreeMap<String, usize>> {
    let mut out = BTreeMap::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (action, n) = part.split_once('=').unwrap_or((part, "1"));
        let n: usize = n
            .trim()
            .parse()
            .map_err(|_| Error::new(format!("`{part}`: write action=slots, as review=2")))?;
        out.insert(action.trim().to_string(), n);
    }
    Ok(out)
}

impl Config {
    fn read(core: &Core, a: &Args) -> Result<Config> {
        let table = core.toml.raw.get("serve").and_then(toml::Value::as_table);
        let get = |name: &str| table.and_then(|t| t.get(name));
        let env = |name: &str| core.ctx.env.var(name).map(str::to_string);
        let listen = a
            .opt("listen")
            .map(str::to_string)
            .or_else(|| env("RATCHET_SERVE_LISTEN"))
            .or_else(|| {
                get("listen")
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
            })
            .filter(|s| !s.is_empty());
        let port = get("port")
            .and_then(toml::Value::as_integer)
            .and_then(|p| u16::try_from(p).ok())
            .unwrap_or(PORT);
        let mut peers = strings(get("peers"));
        if let Some(e) = env("RATCHET_SERVE_PEERS") {
            peers = e
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
        }
        let given: Vec<String> = a.all("peer").iter().map(|s| s.to_string()).collect();
        if !given.is_empty() {
            peers = given;
        }
        let discover = a
            .opt("discover")
            .map(str::to_string)
            .or_else(|| {
                get("discover")
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
            })
            .filter(|s| !s.is_empty());
        let tailnet = match discover.as_deref() {
            None | Some("none") => None,
            Some("tailscale") => {
                let mut f = tailscale::Filter {
                    tags: strings(get("tag")),
                    hosts: strings(get("hosts")),
                    users: strings(get("users")),
                };
                if let Some(t) = a.opt("tag") {
                    f.tags = vec![t.to_string()];
                }
                if f.is_empty() {
                    return Err(Error::new(
                        "discover = \"tailscale\" needs [serve] tag, hosts or users, so the daemon \
                         dials only the team's machines",
                    ));
                }
                Some(f)
            }
            Some(other) => {
                return Err(Error::new(format!(
                    "discover = \"{other}\": the daemon knows `tailscale` (or none)"
                )));
            }
        };
        let tailscale = env("RATCHET_TAILSCALE")
            .or_else(|| {
                get("tailscale")
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "tailscale".into());
        let remote = match a.opt("remote") {
            Some(r) => Some(r.to_string()),
            None => match get("remote").and_then(toml::Value::as_str) {
                Some(r) => Some(r.to_string()),
                None => {
                    let r = core.toml.remote();
                    core.store.has_remote(&r)?.then_some(r)
                }
            },
        }
        .filter(|r| !r.is_empty());
        let work_table = table
            .and_then(|t| t.get("work"))
            .and_then(toml::Value::as_table);
        let mut work: BTreeMap<String, usize> = BTreeMap::new();
        if let Some(t) = work_table {
            for (k, v) in t {
                if let Some(n) = v.as_integer().and_then(|n| usize::try_from(n).ok()) {
                    work.insert(k.clone(), n);
                }
            }
        }
        if let Some(e) = env("RATCHET_SERVE_WORK") {
            work = parse_work(&e)?;
        }
        if let Some(w) = a.opt("work") {
            work = parse_work(w)?;
        }
        work.retain(|_, n| *n > 0);
        let work_every = match a.opt("work-every").and_then(|s| s.parse::<u64>().ok()) {
            Some(n) => Duration::from_secs(n.max(1)),
            None => secs(table, "work_every", 60),
        };
        let stop_after = a
            .opt("for")
            .map(|s| {
                s.parse::<u64>()
                    .map(Duration::from_secs)
                    .map_err(|_| Error::new("--for takes seconds"))
            })
            .transpose()?;
        Ok(Config {
            listen,
            port,
            peers,
            tailnet,
            tailscale,
            remote,
            remote_every: secs(table, "remote_every", 60),
            compare_every: secs(table, "compare_every", 30),
            discover_every: secs(table, "discover_every", 60),
            work,
            work_every,
            settle: get("settle")
                .and_then(toml::Value::as_integer)
                .and_then(|n| u64::try_from(n).ok())
                .unwrap_or(3),
            stop_after,
        })
    }
}

// ---- the daemon

fn serve_dir(core: &Core) -> Result<PathBuf> {
    Ok(core.store.local_dir()?.join("serve"))
}

/// Every live member's key, as text, to the name it signs as: each seat's, and each share that may still
/// sign, as [`client::sign::Me::find`] reads them.
fn members_of(state: &State) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for s in &state.charter.seats {
        out.insert(keys::public_text(&s.key), s.name.clone());
    }
    let Ok(view) = state.view() else {
        return out;
    };
    for l in &state.events {
        if let Body::Share(s) = &l.event.body
            && view.level(&l.id) == Some(Level::Full)
        {
            let used = state
                .events
                .iter()
                .filter(|e| e.event.under == l.id)
                .count() as u64;
            if s.max_events().is_none_or(|m| used < m) {
                out.entry(keys::public_text(&s.key))
                    .or_insert_with(|| state.who(&l.id));
            }
        }
    }
    out
}

/// A digest of the paths a store holds: two stores holding the same paths hold the same content.
fn sum_of(listing: &Listing) -> String {
    let mut h = Sha256::new();
    for path in listing.keys() {
        h.update(path.as_bytes());
        h.update(b"\n");
    }
    hex::encode(&h.finalize())
}

/// Paths a peer may give: events and details. Never the genesis, which both already share.
fn kind_ok(path: &str) -> bool {
    path.starts_with("events/") || path.starts_with("details/")
}

struct Conn {
    key: String,
    instance: String,
    /// The session's hash, which both ends hold alike.
    session: Vec<u8>,
    /// A list arriving in parts.
    partial: Option<BTreeSet<String>>,
    seat: String,
    addr: String,
    dialed: bool,
    writer: Writer,
    since: u64,
    /// Paths sent on this connection after comparing lists, so a path goes once that way.
    sent: BTreeSet<String>,
    received: usize,
    last_list: Option<Instant>,
    quiet_until: Option<Instant>,
}

#[derive(Default)]
struct Dial {
    fails: u32,
    next: Option<Instant>,
    busy: bool,
    error: Option<String>,
    /// Given in config or flags, not found by discovery.
    fixed: bool,
    /// The run of a peer that answered here, so a connection to it from elsewhere covers this address.
    peer: Option<(String, String)>,
}

/// One copy of an item a peer sent: its bytes, the member key that sent it, and since when it waits, in
/// milliseconds.
struct Item {
    bytes: Vec<u8>,
    from: String,
    since: u64,
    /// Whether its grant was held when it came, so its signature was checked: a copy whose grant isn't
    /// held may be forged, and never stops the daemon asking peers for that path.
    signed: bool,
}

/// The batch of what the daemon itself puts back to be tried, as what a keep that failed left: merged at once.
const LOCAL: u64 = 0;

/// What one connection sent, waiting to be tried together: a peer's reply is merged as one batch, apart from
/// what other peers send meanwhile (P319).
#[derive(Default)]
struct Batch {
    /// Events, each path with the copies sent of it.
    events: BTreeMap<String, Vec<Item>>,
    /// Details, until an event names them.
    details: BTreeMap<String, Item>,
    /// When the first item was taken into it, in milliseconds, and when the last was: an `items` message that
    /// brings nothing taken doesn't count.
    first: Option<u64>,
    last: Option<Instant>,
    bytes: usize,
}

/// What peers sent, waiting to be kept. Events that refer to events not here yet wait in the kernel.
#[derive(Default)]
struct Pending {
    /// What each connection sent, by connection.
    batches: BTreeMap<u64, Batch>,
    /// Details of batches merged already that no stored or kept event names, while a copy whose signature was
    /// checked, waiting to be tried or in the kernel, names them by its body (P321).
    retained: BTreeMap<String, Item>,
    /// The events taken that name each detail by their body, indexed as they are taken, so a merge never reads
    /// what waits again. Ids that neither wait nor are pending are pruned at each comparison.
    names: BTreeMap<Digest, BTreeSet<Digest>>,
    bytes: usize,
    /// The bytes of events waiting to be tried: what the half-limit trigger counts, details aside.
    event_bytes: usize,
    /// Bytes waiting, by the account that sent them.
    by_peer: BTreeMap<String, usize>,
}

impl Pending {
    fn has_detail(&self, path: &str) -> bool {
        self.retained.contains_key(path)
            || self.batches.values().any(|b| b.details.contains_key(path))
    }

    /// The copies of an event waiting to be tried, from every connection.
    fn copies<'a>(&'a self, path: &'a str) -> impl Iterator<Item = &'a Item> + 'a {
        self.batches
            .values()
            .filter_map(move |b| b.events.get(path))
            .flatten()
    }

    fn len(&self) -> usize {
        let batches: usize = self
            .batches
            .values()
            .map(|b| b.events.len() + b.details.len())
            .sum();
        batches + self.retained.len()
    }

    fn recount(&mut self) {
        let mut by_peer: BTreeMap<String, usize> = BTreeMap::new();
        let mut event_bytes = 0usize;
        for b in self.batches.values_mut() {
            b.bytes = 0;
            for i in b.events.values().flatten() {
                *by_peer.entry(i.from.clone()).or_default() += i.bytes.len();
                b.bytes += i.bytes.len();
                event_bytes += i.bytes.len();
            }
            for i in b.details.values() {
                *by_peer.entry(i.from.clone()).or_default() += i.bytes.len();
                b.bytes += i.bytes.len();
            }
        }
        for i in self.retained.values() {
            *by_peer.entry(i.from.clone()).or_default() += i.bytes.len();
        }
        self.bytes = by_peer.values().sum();
        self.event_bytes = event_bytes;
        self.by_peer = by_peer;
    }

    /// Puts a copy in a connection's batch.
    fn put(&mut self, conn: u64, path: String, item: Item, event: bool) {
        let n = item.bytes.len();
        self.bytes += n;
        *self.by_peer.entry(item.from.clone()).or_default() += n;
        let b = self.batches.entry(conn).or_default();
        b.first.get_or_insert(item.since);
        b.last = Some(Instant::now());
        b.bytes += n;
        if event {
            self.event_bytes += n;
            b.events.entry(path).or_default().push(item);
        } else {
            b.details.insert(path, item);
        }
    }
}

/// The details an event names by its body: a ruling's reason, evidence's detail, an obligation's question,
/// its own or each of a proposal's, and the digest an unknown kind's body is given by. Read from the body as
/// the kernel reads it, never from a pattern in its bytes.
fn details_named(wire: &[u8]) -> Vec<Digest> {
    let Some(event) = kernel::Event::open(wire).and_then(|(b, _)| kernel::Event::read(&b)) else {
        return Vec::new();
    };
    match event.body {
        Body::Ruling { reason, .. } => vec![reason],
        Body::Evidence(e) => e.detail.into_iter().collect(),
        Body::Obligation { obligation, .. } => obligation.question.into_iter().collect(),
        Body::Proposal(p) => p.obligations.iter().filter_map(|o| o.question).collect(),
        Body::UnknownDigest(d) => vec![d],
        _ => Vec::new(),
    }
}

struct Daemon {
    cfg: Config,
    /// The same store as the core's.
    store: GitRefs,
    dir: PathBuf,
    lid: Digest,
    local: Arc<Local>,
    seat: String,
    listen: Option<String>,
    tx: SyncSender<Ev>,
    ids: Arc<AtomicU64>,
    conns: BTreeMap<u64, Conn>,
    dials: BTreeMap<String, Dial>,
    head: Option<String>,
    listing: Listing,
    sum: String,
    /// The ledger as of `head`, to try what peers send against.
    ledger: Option<Ledger>,
    pending: Pending,
    /// The details the stored events name by their bodies, so a detail is kept only once an event names it.
    named: BTreeSet<Digest>,
    next_merge: Instant,
    /// Whether a drain is due though nothing new came: the ledger was rebuilt under what waits.
    drain_due: bool,
    /// Whether details kept back may be kept or dropped now: the store moved, or what waits was released.
    details_due: bool,
    /// Charter blocks held for a version in the store, by their maker's seat, counted at the last reload.
    held_by_seat: BTreeMap<Digest, usize>,
    refused: u64,
    refused_last: Option<String>,
    next_refusals: Instant,
    remote_last: Option<u64>,
    remote_error: Option<String>,
    slots: slots::Slots,
    started: u64,
    next_compare: Instant,
    next_remote: Instant,
    next_discover: Instant,
    next_status: Instant,
    /// Held while the daemon runs.
    _lock: File,
}

fn lock_file(dir: &Path) -> Result<File> {
    Ok(std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))?)
}

/// Whether a daemon holds this clone's lock.
fn running(dir: &Path) -> bool {
    let Ok(f) = lock_file(dir) else {
        return false;
    };
    matches!(f.try_lock(), Err(TryLockError::WouldBlock))
}

fn daemon(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&[
        "listen",
        "peer",
        "remote",
        "work",
        "work-every",
        "for",
        "discover",
        "tag",
    ])?;
    let mut core = Core::open(ctx, &a)?;
    let cfg = Config::read(&core, &a)?;
    let dir = serve_dir(&core)?;
    std::fs::create_dir_all(&dir)?;
    let lock = lock_file(&dir)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(Error::new(
                "a daemon already serves this clone; `ratchet serve stop` first",
            ));
        }
        Err(TryLockError::Error(e)) => return Err(e.into()),
    }
    let _ = std::fs::remove_file(dir.join("stop"));
    let state = core.load()?;
    // A machine whose grant is only on its peers so far still starts: they decide whether it is a member.
    let seat = core.me(&state).map_or_else(
        |_| "(no grant in this copy yet)".to_string(),
        |me| me.label(&state),
    );
    let key: Key = core.user_key()?;
    let local = Arc::new(Local::new(
        hex::digest(&state.lid()),
        key,
        members_of(&state),
        cfg.compare_every * 3 + Duration::from_secs(10),
        core.root.clone(),
    )?);
    let public = local.public.clone();
    let lid = state.lid();
    drop(state);
    let (tx, rx) = mpsc::sync_channel(1024);
    let ids = Arc::new(AtomicU64::new(1));
    let stopping = Arc::new(AtomicBool::new(false));
    let tailnet = if cfg.tailnet.is_some() || cfg.listen.as_deref() == Some("tailscale") {
        Some(tailscale::status(&cfg.tailscale, &core.ctx.env)?)
    } else {
        None
    };
    let listen = match (cfg.listen.as_deref(), &tailnet) {
        (None, _) | (Some("tailscale"), None) => None,
        (Some("tailscale"), Some(t)) => Some(tailscale::self_addr(t, cfg.port)?),
        (Some(addr), _) => Some(addr.to_string()),
    };
    let listen = match listen {
        None => None,
        Some(addr) => Some(accept(&addr, &local, &tx, &ids, &stopping)?),
    };
    // Hooks that sign on what arrives publish where the daemon syncs.
    if core.push.is_none() {
        core.push.clone_from(&cfg.remote);
    }
    let push = core.push.clone();
    let mut args = vec!["-C".to_string(), core.root.display().to_string()];
    for name in ["key", "key-env"] {
        if let Some(v) = a.opt(name) {
            args.push(format!("--{name}"));
            args.push(v.to_string());
        }
    }
    if let Some(r) = &push {
        args.push("--push".into());
        args.push(r.clone());
    }
    let mut env = core.ctx.env.vars.clone();
    if push.is_none() {
        env.entry("RATCHET_WORK_SETTLE".into())
            .or_insert_with(|| cfg.settle.to_string());
    }
    let program = match core.ctx.env.var("RATCHET_SELF") {
        Some(p) => PathBuf::from(p),
        None => std::env::current_exe()?,
    };
    let slots = slots::Slots::new(
        cfg.work.clone(),
        cfg.work_every,
        program,
        args,
        env,
        core.root.clone(),
        dir.join("logs"),
    );
    let now = Instant::now();
    let mut d = Daemon {
        dials: cfg
            .peers
            .iter()
            .map(|p| {
                (
                    p.clone(),
                    Dial {
                        fixed: true,
                        ..Dial::default()
                    },
                )
            })
            .collect(),
        cfg,
        store: GitRefs::open(&core.root),
        dir,
        lid,
        local,
        seat,
        listen,
        tx,
        ids,
        conns: BTreeMap::new(),
        head: None,
        listing: Listing::new(),
        sum: String::new(),
        ledger: None,
        pending: Pending::default(),
        named: BTreeSet::new(),
        next_merge: now,
        drain_due: false,
        details_due: false,
        held_by_seat: BTreeMap::new(),
        refused: 0,
        refused_last: None,
        next_refusals: now + REFUSALS_EVERY,
        remote_last: None,
        remote_error: None,
        slots,
        started: now_ms(),
        next_compare: now,
        next_remote: now,
        next_discover: now,
        next_status: now,
        _lock: lock,
    };
    if let Some(t) = &tailnet {
        d.discovered(t);
    }
    core.say(format!(
        "serve: as {} ({public}){}{}{}",
        d.seat,
        d.listen
            .as_ref()
            .map_or_else(String::new, |l| format!(", listening on {l}")),
        d.cfg.remote.as_ref().map_or_else(
            || ", no git remote".to_string(),
            |r| format!(", syncing {r}")
        ),
        if d.cfg.work.is_empty() {
            String::new()
        } else {
            format!(
                ", work {}",
                d.cfg
                    .work
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
    ))?;
    let out = d.serve(&mut core, &rx);
    stopping.store(true, Ordering::Relaxed);
    for c in d.conns.values() {
        c.writer.close();
    }
    d.write_status(true);
    out
}

/// Listens, and runs each connection that arrives in a thread of its own, until the daemon stops.
fn accept(
    addr: &str,
    local: &Arc<Local>,
    tx: &SyncSender<Ev>,
    ids: &Arc<AtomicU64>,
    stopping: &Arc<AtomicBool>,
) -> Result<String> {
    let l =
        TcpListener::bind(addr).map_err(|e| Error::new(format!("can't listen on {addr}: {e}")))?;
    l.set_nonblocking(true)?;
    let actual = l.local_addr()?.to_string();
    let (local, tx, ids, stopping) = (local.clone(), tx.clone(), ids.clone(), stopping.clone());
    std::thread::Builder::new()
        .name("ratchet-serve-accept".into())
        .spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                match l.accept() {
                    Ok((s, from)) => {
                        // Too many proving themselves, in all or from this address: dropped at once.
                        let Some(slot) = local.slot_in(from.ip()) else {
                            continue;
                        };
                        let _ = s.set_nonblocking(false);
                        let id = ids.fetch_add(1, Ordering::Relaxed);
                        let (local, tx) = (local.clone(), tx.clone());
                        // A thread that can't start drops the connection.
                        let _ = std::thread::Builder::new()
                            .name("ratchet-peer".into())
                            .spawn(move || {
                                peer::run(s, from.to_string(), false, id, &local, &tx, slot)
                            });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        })?;
    Ok(actual)
}

impl Daemon {
    fn serve(&mut self, core: &mut Core, rx: &Receiver<Ev>) -> Result<()> {
        let end = self.cfg.stop_after.map(|d| Instant::now() + d);
        self.refresh(core)?;
        loop {
            match rx.recv_timeout(TICK) {
                Ok(ev) => self.on(core, ev),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(Error::new("the daemon's connections ended"));
                }
            }
            // What has come, up to a bound, so a busy peer doesn't hold the rest up.
            for _ in 0..1024 {
                match rx.try_recv() {
                    Ok(ev) => self.on(core, ev),
                    Err(_) => break,
                }
            }
            if let Err(e) = self.tick(core) {
                Self::say(core, e.0);
            }
            if self.dir.join("stop").exists() {
                let _ = std::fs::remove_file(self.dir.join("stop"));
                return core.say("serve: stopping");
            }
            if end.is_some_and(|e| Instant::now() >= e) {
                return core.say("serve: stopping, its time is up");
            }
        }
    }

    fn say(core: &mut Core, line: String) {
        let _ = core.say(format!("serve: {line}"));
    }

    fn send(&self, conn: u64, msg: Json) {
        if let Some(c) = self.conns.get(&conn) {
            c.writer.send(msg);
        }
    }

    fn on(&mut self, core: &mut Core, ev: Ev) {
        match ev {
            Ev::Up {
                conn,
                key,
                instance,
                session,
                addr,
                dialed,
                writer,
            } => {
                self.up(core, conn, (key, instance, session), addr, dialed, writer);
            }
            Ev::Down { conn, why } => {
                if let Some(c) = self.conns.remove(&conn) {
                    Self::say(
                        core,
                        format!("peer {} ({}) disconnected: {why}", c.seat, c.addr),
                    );
                    if c.dialed {
                        self.dial_done(&c.addr, Some(why));
                    }
                    // Addresses this connection covered are dialed again, soon.
                    let run = (c.key.clone(), c.instance.clone());
                    for d in self.dials.values_mut() {
                        if d.peer.as_ref() == Some(&run) && !d.busy {
                            d.next = Some(Instant::now() + Duration::from_secs(1));
                        }
                    }
                }
            }
            Ev::Failed { addr, dialed, why } => {
                if dialed {
                    let first = self
                        .dials
                        .get(&addr)
                        .is_none_or(|d| d.error.as_deref() != Some(why.as_str()));
                    if first {
                        Self::say(core, format!("can't reach {addr}: {why}"));
                    }
                    self.dial_done(&addr, Some(why));
                } else {
                    // Counted, and reported once a minute, so a flood of them doesn't flood the log.
                    self.refused += 1;
                    if self.refused_last.is_none() {
                        Self::say(core, format!("refused a connection from {addr}: {why}"));
                    }
                    self.refused_last = Some(format!("{addr}: {why}"));
                }
            }
            Ev::Msg { conn, msg, size } => {
                // Only from a connection the daemon took.
                if self.conns.contains_key(&conn)
                    && let Err(e) = self.message(conn, &msg)
                {
                    Self::say(core, format!("a peer's message: {e}"));
                }
                drop(msg);
                self.local.in_flight.fetch_sub(size, Ordering::Relaxed);
            }
        }
    }

    fn up(
        &mut self,
        core: &mut Core,
        conn: u64,
        (key, instance, session): (String, String, Vec<u8>),
        addr: String,
        dialed: bool,
        writer: Writer,
    ) {
        let seat = self
            .local
            .members
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned()
            .unwrap_or_default();
        let run = (key.clone(), instance.clone());
        if dialed && let Some(d) = self.dials.get_mut(&addr) {
            d.peer = Some(run.clone());
        }
        // Two connections to one run of a peer, by two addresses or both dialing at once: the one whose
        // session's hash is lower, which both ends hold alike and so choose alike.
        let twin = self
            .conns
            .iter()
            .find(|(_, c)| c.key == key && c.instance == instance)
            .map(|(id, c)| (*id, c.session.clone()));
        let crowded = self.conns.values().filter(|c| c.key == key).count() >= PER_KEY;
        let keep = match &twin {
            Some((_, other)) => session < *other,
            None => !crowded,
        };
        if !keep {
            writer.close();
            if dialed && let Some(d) = self.dials.get_mut(&addr) {
                // Covered by the other connection: dialed again only once that one ends.
                d.busy = false;
                d.fails = 0;
                d.error = None;
                d.next = if twin.is_some() {
                    None
                } else {
                    Some(Instant::now() + Duration::from_secs(60))
                };
            }
            return;
        }
        if let Some((other, _)) = twin
            && let Some(c) = self.conns.remove(&other)
        {
            c.writer.close();
            if c.dialed
                && c.addr != addr
                && let Some(d) = self.dials.get_mut(&c.addr)
            {
                d.busy = false;
                d.next = None;
            }
        }
        if dialed {
            self.dial_done(&addr, None);
        }
        Self::say(core, format!("peer {seat} ({addr}) connected"));
        let sum = json!({ "op": "sum", "sum": self.sum, "n": self.listing.len() });
        writer.send(sum);
        self.conns.insert(
            conn,
            Conn {
                key,
                instance,
                session,
                partial: None,
                seat,
                addr,
                dialed,
                writer,
                since: now_ms(),
                sent: BTreeSet::new(),
                received: 0,
                last_list: None,
                quiet_until: None,
            },
        );
    }

    /// A dial ended: connected (`None`), or failed or dropped, to try again after a while.
    fn dial_done(&mut self, addr: &str, error: Option<String>) {
        let Some(d) = self.dials.get_mut(addr) else {
            return;
        };
        d.busy = error.is_none();
        match error {
            None => {
                d.fails = 0;
                d.error = None;
                d.next = None;
            }
            Some(why) => {
                d.fails = d.fails.saturating_add(1);
                let wait = 2u64.saturating_pow(d.fails.min(8)).min(300);
                d.next = Some(Instant::now() + Duration::from_secs(wait));
                d.error = Some(why);
            }
        }
    }

    fn message(&mut self, conn: u64, msg: &Json) -> Result<()> {
        let paths = |name: &str| -> Vec<String> {
            msg.get(name)
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        let now = Instant::now();
        match msg.get("op").and_then(Json::as_str).unwrap_or("") {
            "sum" => {
                let differs = msg.get("sum").and_then(Json::as_str) != Some(self.sum.as_str());
                let Some(c) = self.conns.get_mut(&conn) else {
                    return Ok(());
                };
                let due = c
                    .last_list
                    .is_none_or(|t| now.saturating_duration_since(t) >= LIST_GAP)
                    && c.quiet_until.is_none_or(|t| now >= t);
                if differs && due {
                    c.last_list = Some(now);
                    let all: Vec<&String> = self.listing.keys().collect();
                    let parts: Vec<&[&String]> = all.chunks(LIST_PART).collect();
                    let last = parts.len().saturating_sub(1);
                    for (n, part) in parts.iter().enumerate() {
                        if !c
                            .writer
                            .send(json!({ "op": "list", "paths": part, "more": n < last }))
                        {
                            break;
                        }
                    }
                    if parts.is_empty() {
                        c.writer
                            .send(json!({ "op": "list", "paths": [], "more": false }));
                    }
                }
            }
            "list" => {
                let Some(c) = self.conns.get_mut(&conn) else {
                    return Ok(());
                };
                let mut theirs = c.partial.take().unwrap_or_default();
                theirs.extend(paths("paths"));
                if theirs.len() > LIST_LIMIT {
                    return Err(Error::new("a list past its limit"));
                }
                if msg.get("more").and_then(Json::as_bool) == Some(true) {
                    c.partial = Some(theirs);
                    return Ok(());
                }
                let give: Vec<String> = self
                    .listing
                    .keys()
                    .filter(|p| kind_ok(p) && !theirs.contains(*p))
                    .cloned()
                    .collect();
                let lack = self.lacking(theirs.into_iter().collect());
                let fresh = self.give(conn, &give, true);
                if let Some(c) = self.conns.get_mut(&conn) {
                    // Nothing to swap, as when one end refuses what the other holds: compare less often.
                    c.quiet_until = (fresh == 0 && lack.is_empty()).then(|| now + QUIET);
                }
                self.want(conn, lack);
            }
            "new" => {
                let lack = self.lacking(paths("paths"));
                self.want(conn, lack);
            }
            "ping" => {}
            "want" => {
                let asked: Vec<String> = paths("paths").into_iter().take(WANT_LIMIT).collect();
                self.give(conn, &asked, false);
            }
            "items" => {
                let key = self
                    .conns
                    .get(&conn)
                    .map(|c| c.key.clone())
                    .unwrap_or_default();
                // The account is the member's seat, not its key: a member mints keys with shares, and
                // every key of one seat is one account (formats §3, Bounds; P316).
                let from = self
                    .local
                    .members
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(&key)
                    .cloned()
                    .unwrap_or(key);
                let items = msg
                    .get("items")
                    .and_then(Json::as_array)
                    .map_or(&[][..], Vec::as_slice);
                // Only an item taken moves the batch's quiet time: a message that brings nothing holds no merge back.
                let mut kept = 0usize;
                for it in items {
                    let path = it.get("path").and_then(Json::as_str).unwrap_or("");
                    let bytes = it.get("data").and_then(Json::as_str).and_then(hex::decode);
                    if let Some(bytes) = bytes
                        && self.take(conn, path, bytes, &from)
                    {
                        kept += 1;
                    }
                }
                if let Some(c) = self.conns.get_mut(&conn) {
                    c.received += kept;
                }
            }
            "error" => {
                return Err(Error::new(
                    msg.get("error")
                        .and_then(Json::as_str)
                        .unwrap_or("?")
                        .to_string(),
                ));
            }
            _ => {}
        }
        Ok(())
    }

    fn lacking(&self, paths: Vec<String>) -> Vec<String> {
        paths
            .into_iter()
            .filter(|p| kind_ok(p) && !self.listing.contains_key(p) && !self.has_signed(p))
            .take(WANT_LIMIT)
            .collect()
    }

    fn want(&self, conn: u64, lack: Vec<String>) {
        if !lack.is_empty() {
            self.send(conn, json!({ "op": "want", "paths": lack }));
        }
    }

    /// Queues what it holds at these paths for the connection's writer. After a list, each path goes once;
    /// what a peer asks for by name goes whenever it asks. How many were queued.
    fn give(&mut self, conn: u64, paths: &[String], once: bool) -> usize {
        let Some(c) = self.conns.get_mut(&conn) else {
            return 0;
        };
        // Events before details, so a detail comes after what names it.
        let (events, details): (Vec<&String>, Vec<&String>) = paths
            .iter()
            .filter(|p| kind_ok(p) && !(once && c.sent.contains(*p)))
            .partition(|p| p.starts_with("events/"));
        let items: Vec<(String, String)> = events
            .into_iter()
            .chain(details)
            .filter_map(|p| self.listing.get(p).map(|o| (p.clone(), o.clone())))
            .collect();
        let n = items.len();
        if once {
            c.sent.extend(items.iter().map(|(p, _)| p.clone()));
        }
        c.writer.give(items);
        n
    }

    /// Whether a copy whose signature was checked waits at a path, to be tried or in the kernel, or a detail
    /// does: then the daemon doesn't ask for it. A copy whose grant isn't held may be forged, so it never
    /// stops the daemon asking honest peers for the same path.
    fn has_signed(&self, path: &str) -> bool {
        self.pending.has_detail(path)
            || self.pending.copies(path).any(|i| i.signed)
            || self.waiting_at(path).iter().any(|w| w.signed)
    }

    /// The copies the kernel keeps waiting for what they refer to, of the event at a path.
    fn waiting_at(&self, path: &str) -> Vec<&kernel::Waiting> {
        let id = path.strip_prefix("events/").and_then(hex::parse_digest);
        match (self.ledger.as_ref(), id) {
            (Some(ledger), Some(id)) => ledger.waiting_of(&id).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether these very bytes wait already, to be tried or in the kernel, or the account that sent them has a
    /// copy of the path waiting to be tried, or `COPIES` copies of it wait to be tried from every connection: one
    /// account's forged copies can't fill the room an honest copy needs, and a batch costs about its bytes
    /// (P315, P319). How many copies of one event wait in the kernel is its `copies` bound, applied when they
    /// are offered.
    fn has_event(&self, path: &str, bytes: &[u8], from: &str) -> bool {
        let mut n = 0usize;
        for i in self.pending.copies(path) {
            if i.bytes == bytes || i.from == from {
                return true;
            }
            n += 1;
        }
        n >= COPIES || self.waiting_at(path).iter().any(|w| w.wire == bytes)
    }

    /// Takes an item a peer sent, to keep once the kernel admits it: only at its own path, not held
    /// already, within the bounds for all and for the key that sent it, an event of this ledger whose digest
    /// is its path's and that nothing held refuses already (formats §3, checks 1 to 5: a bad signature under
    /// a grant held here is never taken; another copy of one waiting may wait beside it, so a forged copy
    /// can't keep the honest one out), or a detail whose digest is its path's under a purpose details are
    /// kept for.
    fn take(&mut self, conn: u64, path: &str, bytes: Vec<u8>, from: &str) -> bool {
        let n = bytes.len();
        // Only what waits to be tried counts here, at most one merge's worth: what waits in the kernel has
        // the kernel's bounds, so it never keeps out bytes that would be admitted at once (P316).
        if self.listing.contains_key(path)
            || n > ITEM_LIMIT
            || self.pending.bytes + n > PENDING_LIMIT
            || self.pending.by_peer.get(from).copied().unwrap_or(0) + n > PER_PEER
        {
            return false;
        }
        let item = |bytes, signed| Item {
            bytes,
            from: from.to_string(),
            since: now_ms(),
            signed,
        };
        if let Some(name) = path.strip_prefix("events/") {
            if self.has_event(path, &bytes, from) {
                return false;
            }
            let Some(id) = hex::parse_digest(name) else {
                return false;
            };
            let Some((body, _)) = kernel::Event::open(&bytes) else {
                return false;
            };
            let event = kernel::Event::read(&body);
            let ok = store::event_path(&id) == path
                && Digest::of(kernel::id::EVENT, &body) == id
                && event.as_ref().is_some_and(|e| e.ledger == self.lid);
            // What the bytes, their grant and their `prev` show already: never an event.
            let refused = self
                .ledger
                .as_ref()
                .is_some_and(|l| matches!(l.precheck(&bytes), Err(kernel::Refused::NotAnEvent(_))));
            if !ok || refused {
                return false;
            }
            let signed = match (self.ledger.as_ref(), event) {
                (Some(l), Some(e)) => l.grant(&e.under).is_some(),
                _ => false,
            };
            for d in details_named(&bytes) {
                self.pending.names.entry(d).or_default().insert(id);
            }
            self.pending
                .put(conn, path.to_string(), item(bytes, signed), true);
            return true;
        }
        if let Some(name) = path.strip_prefix("details/") {
            if self.pending.has_detail(path) {
                return false;
            }
            let ok = hex::parse_digest(name).is_some_and(|d| {
                store::detail_path(&d) == path
                    && DETAIL_PURPOSES.iter().any(|p| Digest::of(p, &bytes) == d)
            });
            if ok {
                self.pending
                    .put(conn, path.to_string(), item(bytes, false), false);
            }
            return ok;
        }
        false
    }
}

impl Daemon {
    fn tick(&mut self, core: &mut Core) -> Result<()> {
        let now = Instant::now();
        // A reply comes in many messages: merge a connection's batch once it has all come, so it is one batch,
        // whatever other peers send meanwhile (P315, P319): once nothing has been taken from it for `SETTLE`, or
        // its first item has waited `HOLD`. When the events waiting to be tried from every connection reach half
        // `PENDING_LIMIT`, the largest batch is merged too. A drain, or details kept back, wait for no batch.
        let (at, hold) = (
            now_ms(),
            u64::try_from(HOLD.as_millis()).unwrap_or(u64::MAX),
        );
        let mut due: Vec<u64> = self
            .pending
            .batches
            .iter()
            .filter(|(conn, b)| {
                **conn == LOCAL
                    || b.last
                        .is_none_or(|t| now.saturating_duration_since(t) >= SETTLE)
                    || b.first.is_some_and(|t| at.saturating_sub(t) >= hold)
            })
            .map(|(conn, _)| *conn)
            .collect();
        if due.is_empty()
            && self.pending.event_bytes >= PENDING_LIMIT / 2
            && let Some((conn, _)) = self.pending.batches.iter().max_by_key(|(_, b)| b.bytes)
        {
            due.push(*conn);
        }
        if (!due.is_empty() || self.drain_due || self.details_due) && now >= self.next_merge {
            self.next_merge = now + MERGE_GAP;
            if let Err(e) = self.merge(core, &due) {
                Self::say(core, format!("keeping what peers sent: {e}"));
            }
        }
        let mut changed = self.refresh(core)?;
        if now >= self.next_refusals {
            self.next_refusals = now + REFUSALS_EVERY;
            let away = self.local.turned_away.swap(0, Ordering::Relaxed);
            if self.refused > 1 || away > 0 {
                Self::say(
                    core,
                    format!(
                        "refused {} connection(s) and turned away {away} in the last minute; the last: {}",
                        self.refused,
                        self.refused_last.as_deref().unwrap_or("-")
                    ),
                );
            }
            self.refused = 0;
            self.refused_last = None;
        }
        if now >= self.next_compare {
            self.next_compare = now + self.cfg.compare_every;
            let sum = json!({ "op": "sum", "sum": self.sum, "n": self.listing.len() });
            for c in self.conns.values() {
                c.writer.send(sum.clone());
            }
            let old = now_ms().saturating_sub(u64::try_from(HELD_FOR.as_millis()).unwrap_or(0));
            if let Some(ledger) = self.ledger.as_mut() {
                ledger.release(|w| w.stamp > old);
            }
            self.pending.retained.retain(|_, i| i.since > old);
            self.prune_names();
            self.pending.recount();
            // What was released may have named details kept back: the next merge drops those.
            self.details_due |= !self.pending.retained.is_empty();
        }
        if self.cfg.tailnet.is_some() && now >= self.next_discover {
            self.next_discover = now + self.cfg.discover_every;
            match tailscale::status(&self.cfg.tailscale, &core.ctx.env) {
                Ok(t) => self.discovered(&t),
                Err(e) => Self::say(core, format!("finding peers on the tailnet: {e}")),
            }
        }
        self.dial_due();
        if let Some(remote) = self.cfg.remote.clone()
            && now >= self.next_remote
        {
            self.next_remote = now + self.cfg.remote_every;
            self.remote_sync(core, &remote);
            changed |= self.refresh(core)?;
        }
        let mut lines = Vec::new();
        self.slots.tick(changed, now_ms(), &mut |l| lines.push(l));
        for l in lines {
            Self::say(core, l);
        }
        if now >= self.next_status {
            self.next_status = now + STATUS_EVERY;
            self.write_status(false);
        }
        Ok(())
    }

    /// Notices the store moved, by a peer's items, a sync or a command run beside the daemon: announces
    /// what is new to every peer, reads the ledger again for its members, and drops peers that are no
    /// longer members. Whether it moved.
    fn refresh(&mut self, core: &mut Core) -> Result<bool> {
        let head = self.store.local()?;
        if head == self.head {
            return Ok(false);
        }
        let listing = match &head {
            Some(h) => self.store.listing(h)?,
            None => Listing::new(),
        };
        let new: Vec<String> = listing
            .keys()
            .filter(|p| !self.listing.contains_key(*p) && kind_ok(p))
            .cloned()
            .collect();
        let new_events: Vec<String> = new
            .iter()
            .filter(|p| p.starts_with("events/"))
            .filter_map(|p| listing.get(p).cloned())
            .collect();
        for chunk in new_events.chunks(512) {
            for wire in self.store.read(chunk)? {
                self.named.extend(details_named(&wire));
            }
        }
        // A detail kept back may be named now, by what a command or a sync stored.
        self.details_due |= !new_events.is_empty() && !self.pending.retained.is_empty();
        self.head = head;
        self.listing = listing;
        self.sum = sum_of(&self.listing);
        if !new.is_empty() {
            let msg = json!({ "op": "new", "paths": new });
            for c in self.conns.values() {
                c.writer.send(msg.clone());
            }
        }
        match State::load(&self.store, self.head.as_deref()) {
            Ok(mut s) => {
                // What the kernel kept waiting moves to the ledger as it now is, in its order, the oldest
                // still first; the next merge drains what the move made admissible.
                s.ledger.set_bounds(WAITING);
                if let Some(old) = self.ledger.as_mut() {
                    if !s.ledger.take_waiting(old) {
                        // The store lost an event this machine admitted (a keep that failed): what waits is offered
                        // to the ledger as it now is, oldest first, within its bounds; what that admits is kept at
                        // the next merge.
                        for w in old.release(|_| false) {
                            if let Offered::Admitted(_) =
                                s.ledger.offer(&w.wire, &w.account, w.stamp)
                            {
                                let item = Item {
                                    bytes: w.wire,
                                    from: String::from_utf8_lossy(&w.account).into_owned(),
                                    since: w.stamp,
                                    signed: true,
                                };
                                let path = store::event_path(&w.id);
                                self.pending.put(LOCAL, path, item, true);
                            }
                        }
                    }
                    self.drain_due = true;
                }
                self.held_by_seat = self.held_counts(&s);
                let members = members_of(&s);
                for c in self.conns.values() {
                    if !members.contains_key(&c.key) {
                        c.writer.close();
                    }
                }
                *self
                    .local
                    .members
                    .write()
                    .unwrap_or_else(PoisonError::into_inner) = members;
                self.ledger = Some(s.ledger);
            }
            Err(e) => Self::say(core, format!("reading the ledger: {e}")),
        }
        Ok(true)
    }

    /// Charter blocks the store holds for a version this kernel lacks, by their maker's seat.
    fn held_counts(&self, s: &State) -> BTreeMap<Digest, usize> {
        let mut out: BTreeMap<Digest, usize> = BTreeMap::new();
        let oids: Vec<String> = s
            .unadmitted
            .iter()
            .filter(|(_, why)| why.starts_with("held for kernel version"))
            .filter_map(|(path, _)| self.listing.get(path).cloned())
            .collect();
        for wire in self.store.read(&oids).unwrap_or_default() {
            let seat = kernel::Event::open(&wire)
                .and_then(|(b, _)| kernel::Event::read(&b))
                .and_then(|e| s.ledger.grant(&e.under))
                .map(|g| g.seat);
            if let Some(seat) = seat {
                *out.entry(seat).or_default() += 1;
            }
        }
        out
    }

    /// Takes out of the index of names the events that neither wait to be tried nor wait in the kernel.
    fn prune_names(&mut self) {
        let pending: BTreeSet<Digest> = self
            .pending
            .batches
            .values()
            .flat_map(|b| b.events.keys())
            .filter_map(|p| p.strip_prefix("events/").and_then(hex::parse_digest))
            .collect();
        let ledger = self.ledger.as_ref();
        self.pending.names.retain(|_, ids| {
            ids.retain(|id| {
                pending.contains(id) || ledger.is_some_and(|l| l.waiting_of(id).next().is_some())
            });
            !ids.is_empty()
        });
    }

    /// Keeps what peers sent that the kernel admits, from the batches that are due, each offered alone in the
    /// order `arrange` gives: one new version holding the union, moved only from the version the hooks' first
    /// view was taken at; then the hooks, as after a sync. An event that refers to events not here yet waits in
    /// the kernel, which admits it once they are (formats §3, Waiting); one that can never be an event is
    /// dropped; of several copies of one event, the first the kernel admits is kept. A detail is kept once a
    /// stored or kept event names it by its body; while a copy whose signature was checked, waiting to be tried
    /// or in the kernel, names it, it is kept back; otherwise it is dropped (P321). What can't be kept now waits
    /// to be tried again.
    fn merge(&mut self, core: &mut Core, due: &[u64]) -> Result<()> {
        let Some(ledger) = self.ledger.as_mut() else {
            return Ok(());
        };
        self.drain_due = false;
        self.details_due = false;
        let batches: Vec<Batch> = due
            .iter()
            .filter_map(|c| self.pending.batches.remove(c))
            .collect();
        let mut done: BTreeSet<String> = BTreeSet::new();
        // Admitted here, or before and not kept yet, with the account each came for.
        let mut admitted: Vec<(Digest, String)> = Vec::new();
        let mut refused = 0usize;
        // Charter blocks held for a version this kernel lacks, with their maker's seat.
        let mut held: Vec<(String, Vec<u8>, Option<Digest>)> = Vec::new();
        let seat_of = |l: &Ledger, wire: &[u8]| {
            kernel::Event::open(wire)
                .and_then(|(b, _)| kernel::Event::read(&b))
                .and_then(|e| l.grant(&e.under))
                .map(|g| g.seat)
        };
        let mut drained = Vec::new();
        let mut details: Vec<(String, Item)> = Vec::new();
        for batch in batches {
            let mut trying: Vec<(String, Item)> = Vec::new();
            for (path, copies) in batch.events {
                trying.extend(copies.into_iter().map(|i| (path.clone(), i)));
            }
            details.extend(batch.details);
            // Each after what it names in the batch, then by chain, then the oldest first: no event in a batch
            // that holds all it names waits (P315).
            trying.sort_by_key(|(_, i)| i.since);
            let bytes: Vec<&[u8]> = trying.iter().map(|(_, i)| i.bytes.as_slice()).collect();
            let order = kernel::arrange(&bytes);
            let mut slots: Vec<Option<(String, Item)>> = trying.into_iter().map(Some).collect();
            let trying: Vec<(String, Item)> = order
                .into_iter()
                .filter_map(|i| slots.get_mut(i).and_then(Option::take))
                .collect();
            for (path, item) in trying {
                match ledger.offer(&item.bytes, item.from.as_bytes(), item.since) {
                    Offered::Admitted(id) => {
                        admitted.push((id, item.from.clone()));
                        // Something waits for what was just admitted: a drain now, so what comes next in the
                        // batch finds it admitted too (P322).
                        if ledger.drain_due() {
                            drained.push(ledger.drain());
                        }
                    }
                    // It waits in the kernel, or a bound keeps it out and a peer sends it again.
                    Offered::Waiting(_) | Offered::Unkept(..) => {}
                    Offered::Refused(kernel::Refused::Held(_)) => {
                        let seat = seat_of(ledger, &item.bytes);
                        held.push((path, item.bytes, seat));
                    }
                    Offered::Refused(_) => refused += 1,
                }
            }
        }
        // Then a drain, so what waits is signed, or not, as the ledger now stands.
        drained.push(ledger.drain());
        for d in drained {
            for id in d.admitted {
                // Its copy is gone from what waits: if it must be offered again, it is its maker's seat's.
                let account = ledger
                    .event(&id)
                    .and_then(|e| ledger.grant(&e.under))
                    .map(|g| String::from_utf8_lossy(&g.seat_name).into_owned())
                    .unwrap_or_default();
                admitted.push((id, account));
            }
            for (copy, why) in d.refused {
                match why {
                    kernel::Refused::Held(_) => {
                        let seat = seat_of(ledger, &copy.wire);
                        held.push((store::event_path(&copy.id), copy.wire, seat));
                    }
                    _ => refused += 1,
                }
            }
        }
        let mut events: Vec<(String, Vec<u8>)> = Vec::new();
        let mut accounts: BTreeMap<String, String> = BTreeMap::new();
        // At most HELD_PER_SEAT a maker's seat, counted from the store at the last reload (P318).
        let mut counts = self.held_by_seat.clone();
        for (path, wire, seat) in held {
            let Some(seat) = seat else {
                continue;
            };
            let n = counts.entry(seat).or_default();
            if *n < HELD_PER_SEAT && !self.listing.contains_key(&path) && done.insert(path.clone())
            {
                *n += 1;
                events.push((path, wire));
            }
        }
        for (id, account) in admitted {
            let path = store::event_path(&id);
            if let Some(wire) = ledger.wire(&id)
                && !self.listing.contains_key(&path)
                && done.insert(path.clone())
            {
                accounts.insert(path.clone(), account);
                events.push((path, wire.to_vec()));
            }
        }
        if refused > 0 {
            Self::say(
                core,
                format!("refused {refused} item(s) from peers that aren't events here"),
            );
        }
        let kept_names: BTreeSet<Digest> =
            events.iter().flat_map(|(_, w)| details_named(w)).collect();
        let mut keep = events;
        // A detail is kept once an event names it; one that only a copy still waiting names is kept back while
        // that copy's signature was checked; any other is dropped now, so details nothing names never hold
        // `take()`'s room (P321). Who names it is looked up in the index made as events were taken.
        details.extend(std::mem::take(&mut self.pending.retained));
        let mut signed_pending: Option<BTreeSet<Digest>> = None;
        for (path, item) in details {
            let Some(d) = path.strip_prefix("details/").and_then(hex::parse_digest) else {
                continue;
            };
            if self.named.contains(&d) || kept_names.contains(&d) {
                keep.push((path, item.bytes));
                continue;
            }
            let Some(ids) = self.pending.names.get(&d) else {
                continue;
            };
            let signed = signed_pending.get_or_insert_with(|| {
                self.pending
                    .batches
                    .values()
                    .flat_map(|b| b.events.iter())
                    .filter(|(_, copies)| copies.iter().any(|i| i.signed))
                    .filter_map(|(p, _)| p.strip_prefix("events/").and_then(hex::parse_digest))
                    .collect()
            });
            let waits = ids
                .iter()
                .any(|id| signed.contains(id) || ledger.waiting_of(id).any(|w| w.signed));
            if waits {
                self.pending.retained.insert(path, item);
            }
        }
        self.pending.recount();
        if keep.is_empty() {
            return Ok(());
        }
        let kept = self.keep(core, &keep);
        if kept.is_err() {
            // Tried again on the next merge: the kernel holds these events, and answers admitted again.
            let since = now_ms();
            for (path, bytes) in keep {
                let item = Item {
                    bytes,
                    from: accounts.get(&path).cloned().unwrap_or_default(),
                    since,
                    signed: true,
                };
                let event = path.starts_with("events/");
                self.pending.put(LOCAL, path, item, event);
            }
        }
        kept
    }

    fn keep(&mut self, core: &mut Core, items: &[(String, Vec<u8>)]) -> Result<()> {
        let mut ids: Vec<(String, String)> = Vec::new();
        for (path, bytes) in items {
            ids.push((path.clone(), self.store.put(bytes)?));
        }
        for _ in 0..6 {
            let Some(h) = self.store.local()? else {
                return Err(Error::new("this clone has no ledger"));
            };
            let before = core.snapshot_at(Some(&h));
            let mut listing = self.store.listing(&h)?;
            let mut n = 0usize;
            for (p, o) in &ids {
                if !listing.contains_key(p) {
                    listing.insert(p.clone(), o.clone());
                    n += 1;
                }
            }
            if n == 0 {
                return Ok(());
            }
            let new = self.store.commit(
                &listing,
                std::slice::from_ref(&h),
                &format!("ratchet: {n} item(s) from peers"),
            )?;
            if self.store.advance(&new, Some(&h)).is_ok() {
                Self::say(core, format!("received {n} item(s) from peers"));
                return core.fire(before, None, None);
            }
        }
        Err(Error::new("the store kept moving; trying again"))
    }

    /// Dials the tailnet machines the filter picks, and forgets those it no longer does.
    fn discovered(&mut self, tailnet: &Json) {
        let Some(filter) = &self.cfg.tailnet else {
            return;
        };
        let found: BTreeSet<String> = tailscale::peers(tailnet, filter, self.cfg.port)
            .into_iter()
            .filter(|a| self.listen.as_ref() != Some(a))
            .collect();
        self.dials
            .retain(|addr, d| d.fixed || d.busy || found.contains(addr));
        for addr in found {
            self.dials.entry(addr).or_default();
        }
    }

    fn dial_due(&mut self) {
        let now = Instant::now();
        let connected: BTreeSet<(String, String)> = self
            .conns
            .values()
            .map(|c| (c.key.clone(), c.instance.clone()))
            .collect();
        for (addr, d) in &mut self.dials {
            if d.busy
                || d.next.is_some_and(|n| now < n)
                || d.peer.as_ref().is_some_and(|k| connected.contains(k))
            {
                continue;
            }
            let id = self.ids.fetch_add(1, Ordering::Relaxed);
            let (a, local, tx) = (addr.clone(), self.local.clone(), self.tx.clone());
            let started = std::thread::Builder::new()
                .name("ratchet-peer-dial".into())
                .spawn(move || peer::dial(a, id, &local, &tx));
            if started.is_ok() {
                d.busy = true;
            } else {
                d.next = Some(now + Duration::from_secs(5));
            }
        }
    }

    /// Syncs with the git remote, as `ratchet sync` does, hooks and all.
    fn remote_sync(&mut self, core: &mut Core, remote: &str) {
        let ours = self.listing.len();
        let before = core.snapshot_at(self.head.as_deref());
        let theirs = self.store.fetch(remote).and_then(|v| {
            v.map(|v| self.store.listing(&v).map(|l| l.len()))
                .transpose()
        });
        let synced = theirs.and_then(|theirs| {
            publish::sync(&self.store, remote).map(|head| (theirs.unwrap_or(0), head))
        });
        match synced {
            Ok((theirs, Some(head))) => {
                self.remote_last = Some(now_ms());
                self.remote_error = None;
                let after = self.store.listing(&head).map(|l| l.len()).unwrap_or(ours);
                let data = json!({
                    "remote": remote, "before": ours, "after": after, "pushed": true,
                    "sent": after != theirs, "received": after != ours,
                });
                if let Err(e) = core.fire(before, None, Some(data)) {
                    Self::say(core, format!("hooks after syncing {remote}: {e}"));
                }
            }
            Ok((_, None)) => {}
            Err(e) => {
                if self.remote_error.as_deref() != Some(e.0.as_str()) {
                    Self::say(core, format!("syncing {remote}: {e}"));
                }
                self.remote_error = Some(e.0);
            }
        }
    }

    fn write_status(&self, stopped: bool) {
        let peers: Vec<Json> = self
            .conns
            .values()
            .map(|c| {
                json!({
                    "seat": c.seat, "key": c.key, "instance": c.instance, "addr": c.addr, "dialed": c.dialed,
                    "since": c.since, "received": c.received, "sent": c.sent.len(),
                })
            })
            .collect();
        let connected: BTreeSet<(String, String)> = self
            .conns
            .values()
            .map(|c| (c.key.clone(), c.instance.clone()))
            .collect();
        let dialing: Vec<Json> = self
            .dials
            .iter()
            .filter(|(addr, d)| {
                !d.peer.as_ref().is_some_and(|k| connected.contains(k))
                    && !self.conns.values().any(|c| c.dialed && &c.addr == *addr)
            })
            .map(|(addr, d)| json!({ "addr": addr, "fails": d.fails, "error": d.error, "fixed": d.fixed }))
            .collect();
        let status = json!({
            "pid": std::process::id(),
            "stopped": stopped,
            "started": self.started,
            "updated": now_ms(),
            "seat": self.seat,
            "key": self.local.public,
            "instance": self.local.instance,
            "listen": self.listen,
            "ledger": {
                "id": self.local.ledger, "head": self.head, "items": self.listing.len(),
                "pending": self.pending.len(),
                "held": self.ledger.as_ref().map_or(0, |l| l.waiting().count()),
                "waiting_bytes": self.pending.bytes + self.ledger.as_ref().map_or(0, Ledger::waiting_bytes),
            },
            "refused": { "connections": self.refused, "turned_away": self.local.turned_away.load(Ordering::Relaxed) },
            "peers": peers,
            "dialing": dialing,
            "remote": { "name": self.cfg.remote, "last": self.remote_last, "error": self.remote_error },
            "work": self.slots.json(),
        });
        let tmp = self.dir.join("status.json.tmp");
        let text = serde_json::to_string_pretty(&status).unwrap_or_default();
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, self.dir.join("status.json"));
        }
    }
}

// ---- status and stop

fn read_status(dir: &Path) -> Option<Json> {
    let text = std::fs::read_to_string(dir.join("status.json")).ok()?;
    serde_json::from_str(&text).ok()
}

fn ago(ms: u64) -> String {
    let s = now_ms().saturating_sub(ms) / 1000;
    match s {
        0..60 => format!("{s}s ago"),
        60..3600 => format!("{}m ago", s / 60),
        _ => format!("{}h ago", s / 3600),
    }
}

fn status(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["json"])?;
    let mut core = Core::open(ctx, &a)?;
    let dir = serve_dir(&core)?;
    let Some(mut s) = read_status(&dir).filter(|_| dir.exists()) else {
        if a.has("json") {
            return core.say(json!({ "running": false }).to_string());
        }
        return core.say("serve: no daemon has served this clone");
    };
    let running = running(&dir);
    let age = now_ms().saturating_sub(s.get("updated").and_then(Json::as_u64).unwrap_or(0));
    if let Some(o) = s.as_object_mut() {
        o.insert("running".into(), json!(running));
    }
    if a.has("json") {
        return core.say(s.to_string());
    }
    let text = |v: &Json, p: &str| {
        v.pointer(p)
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string()
    };
    let num = |v: &Json, p: &str| v.pointer(p).and_then(Json::as_u64).unwrap_or(0);
    let mut lines = vec![if running {
        format!(
            "serve: running as {}, pid {}, up since {}{}{}",
            text(&s, "/seat"),
            num(&s, "/pid"),
            ago(num(&s, "/started")),
            s.get("listen")
                .and_then(Json::as_str)
                .map_or_else(String::new, |l| format!(", listening on {l}")),
            if age > BUSY_MS {
                format!(" (busy: its status is {}s old)", age / 1000)
            } else {
                String::new()
            }
        )
    } else {
        format!(
            "serve: not running (last seen {})",
            ago(num(&s, "/updated"))
        )
    }];
    lines.push(format!(
        "ledger: {} item(s){}{}",
        num(&s, "/ledger/items"),
        match num(&s, "/ledger/pending") {
            0 => String::new(),
            n => format!(", {n} from peers not yet kept"),
        },
        match num(&s, "/ledger/held") {
            0 => String::new(),
            n => format!(", {n} waiting for events they refer to"),
        }
    ));
    for p in s
        .get("peers")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        lines.push(format!(
            "peer {} at {} ({}), connected {}, {} item(s) received, {} sent",
            text(&p, "/seat"),
            text(&p, "/addr"),
            if p.get("dialed").and_then(Json::as_bool) == Some(true) {
                "dialed"
            } else {
                "accepted"
            },
            ago(num(&p, "/since")),
            num(&p, "/received"),
            num(&p, "/sent"),
        ));
    }
    for d in s
        .get("dialing")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let err = text(&d, "/error");
        lines.push(if err.is_empty() {
            format!("dialing {}", text(&d, "/addr"))
        } else {
            format!(
                "can't reach {}: {err} ({} tries)",
                text(&d, "/addr"),
                num(&d, "/fails")
            )
        });
    }
    match s.pointer("/remote/name").and_then(Json::as_str) {
        None => lines.push("remote: none; peers only".into()),
        Some(r) => {
            let err = text(&s, "/remote/error");
            lines.push(
                match (
                    s.pointer("/remote/last").and_then(Json::as_u64),
                    err.is_empty(),
                ) {
                    (_, false) => format!("remote {r}: {err}"),
                    (Some(t), true) => format!("remote {r}: synced {}", ago(t)),
                    (None, true) => format!("remote {r}: not synced yet"),
                },
            );
        }
    }
    if let Some(work) = s.get("work").and_then(Json::as_object) {
        for (action, w) in work {
            let running = w
                .get("running")
                .and_then(Json::as_array)
                .map_or(0, Vec::len);
            let last = match w.get("last") {
                Some(l) if l.get("error").is_some() => {
                    format!("; can't start: {}", text(l, "/error"))
                }
                Some(l) if !l.is_null() => format!(
                    "; last ended {} with {}",
                    ago(num(l, "/ended")),
                    l.get("code")
                        .and_then(Json::as_i64)
                        .map_or_else(|| "a signal".into(), |c| format!("exit {c}"))
                ),
                _ => String::new(),
            };
            lines.push(format!(
                "work {action}: {running} of {} slot(s) running{last}",
                num(w, "/slots")
            ));
        }
    }
    core.say(lines.join("\n"))
}

fn stop(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&[])?;
    let mut core = Core::open(ctx, &a)?;
    let dir = serve_dir(&core)?;
    if !dir.exists() || !running(&dir) {
        return core.say("serve: no daemon is running here");
    }
    std::fs::write(dir.join("stop"), b"")?;
    let until = Instant::now() + Duration::from_secs(30);
    while Instant::now() < until {
        if !running(&dir) {
            return core.say("serve: stopped");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(Error::new(
        "asked the daemon to stop; it hasn't yet (it may be running hooks or a sync)",
    ))
}

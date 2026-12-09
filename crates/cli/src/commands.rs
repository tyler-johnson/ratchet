//! The core commands, and the dispatch of every other to a plugin.

use crate::Ctx;
use crate::args::Args;
use crate::core::{Core, Signing, evidence_body, find_root};
use client::constitution::{self, FILE, Toml, fields};
use client::keys::{self, Key};
use client::publish::{self, Target};
use client::sign::Me;
use client::state::{self, BlockInfo, Honor, REVISION, State, short_rev};
use client::store::{Store, Update};
use client::summary::Summary;
use client::{Error, Result, hex};
use kernel::cbor::Value;
use kernel::proof::{self, Checker, Outcome as Checked, Question, Said, Side};
use kernel::{Digest, Genesis, NotGenesis, Root};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const USAGE: &str = "\
ratchet: a first trial of Ratchet's software domain (crates/cli/README.md)

Core commands:
  key new [--name N] [--seat S] | key show   make an Ed25519 key file in your config directory, or show one
  key seat [<seat> | --unset] [--name N | --public P]   the seat a key speaks for on this machine
  init --template | init [--new-nonce]     write a default ratchet.toml; make genesis from it, import each commons
  propose [<rev>] [--title T]              propose a revision against the commons' head, through its domain plugin
  approve | veto <proposal> [-m R]         sign a ruling;  also: waive <p> --obligation O, set-aside <event>
  evidence run --obligation O -- <cmd...>  run a command in a checkout of the proposal, sign the result
  evidence record --obligation O --result pass|fail|unable [--reason R]   sign a result found elsewhere
  status [<proposal>] [--json] [--all]     the kernel's decision, and what is missing
  status --machine [--json]                this machine: the daemon, a pause, gates, sessions, holds, the queue, its log
  land <proposal> [--checkpoint] [--ff-only] [--no-check]   report the block when open, and apply it
                                           through the domain; onto a moved head when its change doesn't overlap
  check-landed [<block>] [-- <cmd...>]     run the commons' check on a landed tree, the head's by default; record it
  observe [<rev>]                          report the block for where the commons' revision is now
  checkpoint                               pin every commons' head with an empty charter block
  log [--all]                              the chain of blocks
  prove <proposal> [--out F]               write a proof of the decision that proof::Checker accepts
  check-proof <file> [--ledger ID]         check a proof without the ledger
  sync [<remote>] [--pull-only]            fetch the remote's events, join them, push
  unshare <share> [--honor all|own|none]   revoke a share from now on, by a grant above it, honoring what it signed
  plugins [list]                           the plugins this repository can run, with their protocol version
  plugins new <name> --lang python|typescript|rust   write a working plugin to start from
  intake serve --source S --listen ADDR --secret-env VAR   receive signed pushes for a source
  serve [--listen ADDR|tailscale] [--peer ADDR|TICKET]... [--transport tcp,iroh] [--work review=2,...]
                                           the daemon: peers, sync, work
  serve status [--json] | serve stop       what the daemon is doing; stop it
  serve ticket [--json]                    this machine's iroh ticket, for teammates' peers files
  serve peers [add|remove <ticket>...]     this clone's own peers file (iroh tickets, host:port)
  board [url] | board data [--json] [--who me|<seat>]
                                           open the board the daemon serves ([serve.board]); what it shows
  signer serve [--config F] | signer status [--json] | signer stop
                                           hold keys in a process of their own, each signing only what its policy allows

Anything else runs a plugin: `ratchet <name> ...` starts ratchet-<name> (or [plugins] in ratchet.toml),
or the plugin that declares the command, as `ratchet signal list` from ratchet-flow.

Options before a plugin's name, anywhere for core commands: -C <dir>, --key <name|path>, --key-env <VAR>,
--signer <socket|default> (or RATCHET_SIGNER), --push <remote>, --commons <name>. Plugins never see a key:
the core signs what they draft.";

const CORE: &[&str] = &[
    "help",
    "key",
    "init",
    "propose",
    "approve",
    "veto",
    "waive",
    "set-aside",
    "evidence",
    "status",
    "land",
    "check-landed",
    "observe",
    "checkpoint",
    "log",
    "prove",
    "check-proof",
    "sync",
    "unshare",
    "plugins",
    "intake",
    "serve",
    "signer",
    "board",
];

pub(crate) fn run(raw: &[String], ctx: &mut Ctx) -> Result<()> {
    run_status(raw, ctx).map(|_| ())
}

/// Runs a command, and gives the status `ratchet` exits with: 0, or what a plugin's command asked for
/// with `exit_status`, as `ratchet mux run` passes on its session's.
pub(crate) fn run_status(raw: &[String], ctx: &mut Ctx) -> Result<u8> {
    // Global options before the command, so a plugin's own arguments stay its own.
    let mut lead: Vec<String> = Vec::new();
    let mut rest = raw.iter().peekable();
    while let Some(a) = rest.peek() {
        let takes = [
            "-C",
            "--key",
            "--key-env",
            "--signer",
            "--push",
            "--commons",
        ];
        if takes.contains(&a.as_str()) {
            lead.push((*a).clone());
            rest.next();
            if let Some(v) = rest.next() {
                lead.push(v.clone());
            }
        } else if takes.iter().any(|t| a.starts_with(&format!("{t}="))) {
            lead.push((*a).clone());
            rest.next();
        } else {
            break;
        }
    }
    let tail: Vec<String> = rest.cloned().collect();
    let Some(cmd) = tail.first().cloned() else {
        return ctx.say(USAGE).map(|()| 0);
    };
    let is_core = CORE.contains(&cmd.as_str());
    let all: Vec<String> = if is_core {
        lead.iter().chain(tail.iter().skip(1)).cloned().collect()
    } else {
        lead.clone()
    };
    let a = Args::parse(&all)?;
    if let Some(dir) = a.opt("C") {
        let dir = Path::new(dir);
        ctx.env.cwd = if dir.is_absolute() {
            dir.to_path_buf()
        } else {
            ctx.env.cwd.join(dir)
        };
    }
    if !is_core {
        return plugin_command(ctx, &a, &cmd, tail.get(1..).unwrap_or_default());
    }
    let done = match cmd.as_str() {
        "help" => ctx.say(USAGE),
        "key" => key(ctx, a),
        "init" => init(ctx, a),
        "propose" => propose(ctx, a),
        "approve" | "veto" => rule(ctx, a, &cmd),
        "waive" => waive(ctx, a),
        "set-aside" => set_aside(ctx, a),
        "evidence" => evidence(ctx, a),
        "status" => status(ctx, a),
        "land" => land(ctx, a),
        "check-landed" => check_landed(ctx, a),
        "observe" => observe(ctx, a),
        "checkpoint" => checkpoint(ctx, a),
        "log" => log(ctx, a),
        "prove" => prove(ctx, a),
        "check-proof" => check_proof(ctx, a),
        "sync" => sync(ctx, a),
        "unshare" => unshare(ctx, a),
        "plugins" => crate::scaffold::plugins(ctx, a),
        "intake" => crate::intake::run(ctx, a),
        "serve" => crate::serve::run(ctx, a),
        "board" => crate::board::run(ctx, a),
        "signer" => crate::signer::run(ctx, a),
        other => Err(Error::new(format!("no command `{other}`"))),
    };
    done.map(|()| 0)
}

/// `ratchet <name> ...`: the plugin of that name, or the one that declares the command. Gives the
/// status its result asks `ratchet` to exit with, `exit_status` (0 to 255), else 0.
fn plugin_command(ctx: &mut Ctx, a: &Args, cmd: &str, args: &[String]) -> Result<u8> {
    let mut core = Core::open(ctx, a)?;
    let (plugin, command, args) = if core.installed(cmd) {
        let sub = args.first().cloned().unwrap_or_default();
        (
            cmd.to_string(),
            sub,
            args.get(1..).unwrap_or_default().to_vec(),
        )
    } else {
        let mut owner = None;
        for name in core.toml.plugins.keys().cloned().collect::<Vec<_>>() {
            if let Ok(d) = core.describe(&name)
                && d.commands.iter().any(|c| c.name == cmd)
            {
                owner = Some(name);
                break;
            }
        }
        let owner = owner.ok_or_else(|| {
            Error::new(format!(
                "no command `{cmd}`, and no plugin `ratchet-{cmd}` on the PATH or in [plugins]; see `ratchet help`"
            ))
        })?;
        (owner, cmd.to_string(), args.to_vec())
    };
    let signing = match core.toml.source_of_plugin(&plugin) {
        Some((name, _)) => Signing::Source(name.clone()),
        None => Signing::User,
    };
    core.pull_for_push()?;
    let before = core.snapshot();
    let commons = core.commons(a);
    let done = core.call(
        &plugin,
        "command",
        json!({ "command": command, "args": args, "commons": commons }),
        &signing,
    )?;
    let synced = done.get("synced").cloned();
    core.fire(before, None, synced)?;
    Ok(done
        .get("exit_status")
        .and_then(Json::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .unwrap_or(0))
}

// ---- keys

fn key(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["name", "seat", "unset", "public"])?;
    let sub = a.take().unwrap_or_else(|| "show".into());
    let name = a.opt("name").unwrap_or("default").to_string();
    match sub.as_str() {
        "new" => {
            // A new key's seat is set on the ledger the command runs in, a seat's name being its ledger's own:
            // where there is none, or no such seat, nothing is made (P446).
            let seat = match a.opt("seat") {
                Some(seat) => Some((seat.to_string(), seat_ledger(ctx, &a, Some(seat))?.0)),
                None => None,
            };
            let key = Key::generate(&name)?;
            // Never inside a repository: one with a ratchet.toml, or any version-controlled directory.
            let cwd = ctx.env.cwd.clone();
            let repo = find_root(&cwd).or_else(|| {
                cwd.ancestors()
                    .find(|d| d.join(".git").exists())
                    .map(Path::to_path_buf)
            });
            let path = keys::write_new(&ctx.env, &key, repo.as_deref())?;
            ctx.say(format!("public key: {}", key.public_text()?))?;
            ctx.say(format!("key file:   {}", path.display()))?;
            if let Some((seat, ledger)) = seat {
                let at = keys::set_seat(&ctx.env, &ledger, &key.public()?, Some(&seat))?;
                ctx.say(format!(
                    "key `{name}` speaks for seat `{seat}` on this ledger, {}, on this machine (set in {}): the \
                     client signs its work here only under its shares from `{seat}` (decisions P439, P446)",
                    hex::short(&ledger),
                    at.display()
                ))?;
            }
            ctx.say("Send the public key to whoever writes ratchet.toml. Keep the file private; it signs as you.")
        }
        "seat" => key_seat(ctx, &mut a),
        "show" => {
            let mut p = keys::Pick {
                key: a.opt("key").map(str::to_string),
                env: a.opt("key-env").map(str::to_string),
                signer: a.opt("signer").map(str::to_string),
            };
            if a.has("name") {
                p.key = Some(name);
            }
            let key = keys::load(&ctx.env, &p)?;
            ctx.say(key.public_text()?)
        }
        other => Err(Error::new(format!("no `key {other}`: new, show or seat"))),
    }
}

/// The ledger a key's seat is set on: the one the command runs in, its genesis id, and its state, where
/// `seat`, if given, is one of its seats. Refused outside a ledger, a seat's name being its ledger's own
/// (P446), and where `seat` is no seat here, naming the ledger's.
fn seat_ledger(ctx: &mut Ctx, a: &Args, seat: Option<&str>) -> Result<(Digest, std::rc::Rc<State>)> {
    let outside = |why: &str| {
        Error::new(format!(
            "a key's seat is set on the ledger the command runs in, as a seat's name belongs to its ledger, and \
             {why}: run `ratchet key seat` or `ratchet key new --seat` in the ledger's repository (decisions \
             P446)"
        ))
    };
    let core = Core::open(ctx, a).map_err(|e| outside(&e.0))?;
    let state = core.load().map_err(|e| outside(&e.0))?;
    if let Some(name) = seat
        && state.seat_named(name).is_none()
    {
        let mut seats: Vec<&str> = state.charter.seats.iter().map(|s| s.name.as_str()).collect();
        seats.sort_unstable();
        return Err(Error::new(format!(
            "`{name}` is no seat of this ledger, {}: its seats are {} (decisions P439, P446)",
            hex::short(&state.lid()),
            seats.join(", ")
        )));
    }
    Ok((state.lid(), state))
}

/// `ratchet key seat [<seat> | --unset] [--name N | --public P]`: shows, sets or unsets the seat a key speaks
/// for on this ledger, on this machine (P439, P446). The ledger names no seat for a key, so the key's own
/// config does, for each ledger, a seat's name being its ledger's own: where it names one, the client signs
/// the key's work there only under its shares from that seat, a share under another seat never takes it, and
/// `ratchet unshare` signs only under its grants there. `RATCHET_SEAT` names it for the key a command signs
/// with, over the file, on whichever ledger the command runs in; `--public` names a key this machine doesn't
/// hold, as a member's machine watching an agent's. Refused outside a ledger. Setting or unsetting a key
/// rewrites every line naming it on the ledger, so a key named twice is repaired (P448).
fn key_seat(ctx: &mut Ctx, a: &mut Args) -> Result<()> {
    let given = a.take();
    if given.is_some() && a.has("unset") {
        return Err(Error::new("`key seat` takes a seat or `--unset`, not both"));
    }
    let (ledger, state) = seat_ledger(ctx, a, given.as_deref())?;
    let here = hex::short(&ledger);
    let (label, public, own) = match a.opt("public") {
        Some(p) => {
            let public = keys::parse_public(p)?;
            (format!("key {}", keys::public_text(&public)), public, false)
        }
        None => {
            let mut p = keys::Pick {
                key: a.opt("key").map(str::to_string),
                env: a.opt("key-env").map(str::to_string),
                signer: a.opt("signer").map(str::to_string),
            };
            if let Some(n) = a.opt("name") {
                p.key = Some(n.to_string());
            }
            let key = keys::load(&ctx.env, &p)?;
            (
                format!("key `{}` ({})", key.name(), key.public_text()?),
                key.public()?,
                true,
            )
        }
    };
    // A key holding a seat signs under it whatever the setting says (P438, P439).
    let holds = state
        .charter
        .seat_by_key(&public)
        .first()
        .map(|s| s.name.clone());
    if given.is_some() || a.has("unset") {
        let at = keys::set_seat(&ctx.env, &ledger, &public, given.as_deref())?;
        if let Some(seat) = &given {
            ctx.say(format!(
                "{label} speaks for seat `{seat}` on this ledger, {here}, on this machine (set in {}): the client \
                 signs its work here only under its shares from `{seat}`, never another seat's (decisions P439, \
                 P446)",
                at.display()
            ))?;
        } else {
            ctx.say(format!(
                "{label} names no seat it speaks for on this ledger, {here}, on this machine now (set in {})",
                at.display()
            ))?;
        }
        if own && let Some(over) = ctx.env.var("RATCHET_SEAT") {
            ctx.say(format!(
                "note: RATCHET_SEAT is set, to `{over}`, and names this key's seat over the file"
            ))?;
        }
        if let Some(seat) = holds {
            ctx.say(format!(
                "note: the key holds seat `{seat}` here, and signs under it whatever this says (decisions P439)"
            ))?;
        }
        return Ok(());
    }
    match keys::seat_of(&ctx.env, &ledger, &public, own)? {
        Some((seat, keys::SeatFrom::Env)) => ctx.say(format!(
            "{label} speaks for seat `{seat}` on this ledger, {here} (set by RATCHET_SEAT): the client signs its \
             work here only under its shares from `{seat}` (decisions P439, P447)"
        )),
        Some((seat, keys::SeatFrom::File(at))) => ctx.say(format!(
            "{label} speaks for seat `{seat}` on this ledger, {here} (set in {}): the client signs its work here \
             only under its shares from `{seat}` (decisions P439, P446)",
            at.display()
        )),
        None => ctx.say(format!(
            "{label} names no seat it speaks for on this ledger, {here}: the client signs under its shares from \
             any seat, and refuses where its newest are under several. `ratchet key seat <seat>` names one \
             (decisions P439, P446)"
        )),
    }
}

// ---- init

/// The kernel's reason a genesis isn't one (formats §9), said for whoever wrote `ratchet.toml`.
fn explain_refused(why: &NotGenesis) -> String {
    let entry = |n: &[u8]| String::from_utf8_lossy(n).into_owned();
    let adopted = |what: String| format!("it couldn't be adopted (judging §7): {what}");
    let what = match why {
        NotGenesis::Bytes => "its bytes aren't one encoding of a genesis".to_string(),
        NotGenesis::Parent => "it names a parent ledger, and forks aren't built yet".to_string(),
        NotGenesis::Protocol => "its protocol isn't 1".to_string(),
        NotGenesis::Hash => "its hash isn't 1, SHA-256".to_string(),
        NotGenesis::Versions => {
            "its kernel versions must be at least one, rising, each above 0".to_string()
        }
        NotGenesis::Nonce => "its nonce is shorter than 16 bytes".to_string(),
        NotGenesis::Entry(n) => format!("the entry `{}` doesn't read", entry(n)),
        NotGenesis::Ended(n) => format!(
            "the entry `{}` ends a seat, and nothing has ended yet",
            entry(n)
        ),
        NotGenesis::Kernel => "its `kernel` entry names a version it doesn't list".to_string(),
        NotGenesis::Root(n) => adopted(format!("`{}` names no seat", entry(n))),
        NotGenesis::Reads(n) => adopted(format!(
            "`{}` reads a commons the constitution doesn't have",
            entry(n)
        )),
        NotGenesis::Rule => adopted("there is no rule for the charter: set `[charter] rule`".into()),
        NotGenesis::Order => adopted(
            "no seat holds `order charter` on every name of the charter, so nobody could make a charter block"
                .into(),
        ),
        NotGenesis::Propose => adopted(
            "no seat holds `propose charter` on every name of the charter, so nobody could amend it".into(),
        ),
        NotGenesis::Waive(n) => adopted(format!(
            "obligation `{}` is on the charter, and fewer than two seats may waive it (`rule/waive charter`); it takes two",
            entry(n)
        )),
        NotGenesis::Open => adopted(
            "the charter's rule could open no change: some seat must be able to propose and the rule be met by \
             seats that may rule, each reaching a root (leave `root` unset or true)"
                .into(),
        ),
    };
    format!("the kernel refuses this genesis ({}): {what}", why.name())
}

fn nonce() -> Result<String> {
    let mut n = [0u8; 16];
    getrandom::fill(&mut n).map_err(|e| Error::new(format!("no randomness: {e}")))?;
    Ok(hex::encode(&n))
}

fn init(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["template", "new-nonce", "force"])?;
    let dir = find_root(&ctx.env.cwd).unwrap_or_else(|| ctx.env.cwd.clone());
    let path = dir.join(FILE);
    if a.has("template") {
        if path.exists() && !a.has("force") {
            return Err(Error::new(format!(
                "{} exists; pass --force to replace it",
                path.display()
            )));
        }
        let pick = keys::Pick {
            key: a.opt("key").map(str::to_string),
            env: a.opt("key-env").map(str::to_string),
            signer: a.opt("signer").map(str::to_string),
        };
        let me = keys::load(&ctx.env, &pick)
            .ok()
            .and_then(|k| k.public_text().ok());
        std::fs::write(&path, constitution::template(me.as_deref(), &nonce()?))?;
        ctx.say(format!("wrote {}", path.display()))?;
        return ctx.say(
            "Put each member's and CI's public key in it, adjust the rules, commit it to the branch, then run `ratchet init`.",
        );
    }
    if a.has("new-nonce") {
        let text = std::fs::read_to_string(&path)?;
        let toml = Toml::parse(&text)?;
        if toml.ledger.is_some() {
            return Err(Error::new(
                "ratchet.toml has a [ledger] already; add `nonce = \"<32 hex digits>\"` there",
            ));
        }
        std::fs::write(
            &path,
            format!("{text}\n[ledger]\nnonce = \"{}\"\n", nonce()?),
        )?;
        return ctx.say("added a [ledger] nonce to ratchet.toml");
    }
    let mut core = Core::open(ctx, &a)?;
    let (bytes, questions) = core.toml.genesis()?;
    let genesis = Genesis::parse(&bytes).map_err(|why| Error::new(explain_refused(&why)))?;
    if let Some(head) = core.store.local()? {
        let state = State::load(&core.store, Some(&head))?;
        if state.genesis.id == genesis.id {
            return core.say(format!(
                "already a ledger here: {}",
                hex::digest(&genesis.id)
            ));
        }
        return Err(Error::new(
            "this clone holds another ledger's events; ratchet.toml no longer describes it",
        ));
    }
    let remote = core.toml.remote();
    if core.store.has_remote(&remote)? && core.store.fetch(&remote)?.is_some() {
        return Err(Error::new(format!(
            "{remote} already has a ledger: run `ratchet sync` to fetch it"
        )));
    }
    let mut listing = client::store::Listing::new();
    client::store::add(
        &core.store,
        &mut listing,
        client::store::GENESIS.into(),
        &bytes,
    )?;
    for (d, q) in &questions {
        client::store::add(&core.store, &mut listing, client::store::detail_path(d), q)?;
    }
    let first = core.store.commit(&listing, &[], "ratchet: genesis")?;
    core.store.advance(&first, None)?;
    core.say(format!("ledger {}", hex::digest(&genesis.id)))?;
    // Import each commons as its domain has it now: blocks naming no proposal, so `uncertified`.
    let state = core.load()?;
    let me = core.me(&state);
    for c in state.charter.commons.clone() {
        if core.domain_of(&c).is_err() {
            core.say(format!("`{c}` names no domain; it starts empty"))?;
            continue;
        }
        let head = core.domain(&c, "head", json!({}))?;
        let Some(revision) = head
            .get("revision")
            .and_then(Json::as_str)
            .map(str::to_string)
        else {
            core.say(format!(
                "`{c}`: its domain has no revision yet; it starts empty"
            ))?;
            continue;
        };
        match &me {
            Ok(me) if me.may("order", &c) => {
                let said = report_revision(&mut core, me, &c, &revision, &Target::default())?;
                core.say(format!(
                    "`{c}`: imported {} as {said}",
                    short_rev(&revision)
                ))?;
            }
            _ => core.say(format!(
                "`{c}`: your key can't order it; an orderer runs `ratchet observe` to import it"
            ))?,
        }
    }
    core.say("Next: `ratchet sync` to publish the ledger to the remote, then each member runs `ratchet sync`.")
}

// ---- blocks

fn report_body(
    commons: &str,
    below: &BlockInfo,
    change: &[kernel::event::Change],
    target: &kernel::Manifest,
    outside: Option<&str>,
    proposal: Option<Digest>,
) -> Value {
    fields([
        (0, Value::Bytes(commons.as_bytes().to_vec())),
        (
            1,
            Value::Int(i64::try_from(below.height + 1).unwrap_or(i64::MAX)),
        ),
        (2, below.id.value()),
        (3, state::rows(change)),
        (4, target.root(Root::Full).value()),
        (
            5,
            outside.map_or(Value::Null, |c| Value::Bytes(c.as_bytes().to_vec())),
        ),
        (6, proposal.map_or(Value::Null, |p| p.value())),
    ])
}

/// A change cut so each piece's rows encode to well under the 64 KiB a body may hold.
fn chunked(change: &[kernel::event::Change]) -> Vec<Vec<kernel::event::Change>> {
    const ROOM: usize = 60 * 1024;
    let mut out: Vec<Vec<kernel::event::Change>> = vec![Vec::new()];
    let mut size = 0;
    for row in change {
        let n = kernel::cbor::encode(&state::rows(std::slice::from_ref(row))).len();
        if size + n > ROOM && out.last().is_some_and(|c| !c.is_empty()) {
            out.push(Vec::new());
            size = 0;
        }
        size += n;
        if let Some(last) = out.last_mut() {
            last.push(row.clone());
        }
    }
    out
}

/// Reports the block for a revision of a commons, naming the proposal whose tree it is if one is based
/// on the head, open or not; otherwise none, so `uncertified`.
fn report_revision(
    core: &mut Core,
    me: &Me,
    commons: &str,
    revision: &str,
    to: &Target,
) -> Result<String> {
    let (canonical, _, target) = core.root_of(commons, revision)?.ok_or_else(|| {
        Error::new(format!(
            "`{revision}` isn't a revision `{commons}`'s domain knows"
        ))
    })?;
    let mut said = String::new();
    let ff_only = crate::onto::fast_forward_only(&core.toml, commons);
    core.publish(me, to, |state, signer| {
        let view = state.view()?;
        let chain = state.chain(&view, commons)?;
        let head = chain
            .last()
            .ok_or_else(|| Error::new("a chain has genesis"))?;
        let change = state::diff(&head.manifest, &target);
        if change.is_empty() {
            said = "nothing new: the head has that tree".into();
            return Ok(Vec::new());
        }
        let head_root = head.manifest.root(Root::Full);
        let named = state
            .proposals_for_root(&chain, commons, &target.root(Root::Full), Some(&canonical))
            .into_iter()
            .find(|p| state.proposal(p).is_some_and(|(p, _)| p.base == head_root));
        if let Some(p) = named {
            let body = report_body(commons, head, &change, &target, Some(&canonical), Some(p));
            let id = signer.sign("block", body, &[])?;
            said = format!("block {} naming {}", hex::short(&id), hex::short(&p));
            return Ok(Vec::new());
        }
        // A merge on the host onto a head that moved since a proposal's base: named only when the tree
        // is exactly the head with that proposal's change, and its decision is open there, so the
        // kernel matches the block, as `land` onto a moved head would have made it.
        let onto = (!ff_only)
            .then(|| {
                state.proposals(commons).into_iter().find(|(id, p, _)| {
                    p.base != head_root
                        && state.landing(&view, &chain, id).is_none()
                        && head
                            .manifest
                            .apply(&p.change)
                            .is_some_and(|m| m.root(Root::Full) == target.root(Root::Full))
                        && view
                            .judge_made(id, Some(head.height + 1), &me.grant)
                            .is_some_and(|j| j.open)
                })
            })
            .flatten();
        if let Some((p, proposal, _)) = onto {
            let body = report_body(
                commons,
                head,
                &proposal.change,
                &target,
                Some(&canonical),
                Some(p),
            );
            let id = signer.sign("block", body, &[p])?;
            said = format!(
                "block {} naming {}, onto a head that moved since its base",
                hex::short(&id),
                hex::short(&p)
            );
            return Ok(Vec::new());
        }
        let chunks = chunked(&change);
        let mut below = head.clone();
        let mut ids = Vec::new();
        for (i, chunk) in chunks.iter().enumerate() {
            let manifest = below
                .manifest
                .apply(chunk)
                .ok_or_else(|| Error::new("a change doesn't apply"))?;
            let outside = (i + 1 == chunks.len()).then_some(canonical.as_str());
            let body = report_body(commons, &below, chunk, &manifest, outside, None);
            ids.push(signer.sign("block", body, &[])?);
            let report = kernel::Report {
                commons: commons.as_bytes().to_vec(),
                height: u64::try_from(below.height + 1).unwrap_or(u64::MAX),
                prev: below.id,
                change: Vec::new(),
                root: manifest.root(Root::Full),
                outside: outside.map(|c| c.as_bytes().to_vec()),
                proposal: None,
            };
            below = BlockInfo {
                id: report.id(),
                height: below.height + 1,
                event: below.event,
                report: Some(report),
                manifest,
                revision: outside.map(str::to_string),
            };
        }
        let shown: Vec<String> = ids.iter().map(hex::short).collect();
        said = format!(
            "block{} {} naming no proposal (uncertified)",
            if ids.len() > 1 { "s" } else { "" },
            shown.join(", ")
        );
        Ok(Vec::new())
    })?;
    Ok(said)
}

// ---- propose

fn propose(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["title", "if-missing"])?;
    let mut core = Core::open(ctx, &a)?;
    core.pull_for_push()?;
    let commons = core.commons(&a);
    let rev = a.take().unwrap_or_else(|| "HEAD".into());
    let state = core.load()?;
    let me = core.me(&state)?;
    let (head_rev, head_root) = {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let head = chain
            .last()
            .ok_or_else(|| Error::new("a chain has genesis"))?;
        (head.revision.clone(), head.manifest.root(Root::Full))
    };
    let found = core.domain(
        &commons,
        "before-propose",
        json!({ "revision": rev, "head": head_rev, "title": a.opt("title") }),
    )?;
    let revision = found
        .get("revision")
        .and_then(Json::as_str)
        .ok_or_else(|| {
            Error::new(format!(
                "`{rev}` isn't a revision `{commons}`'s domain knows"
            ))
        })?
        .to_string();
    let context = found.get("context").cloned().unwrap_or(json!({}));
    let issues = found.get("issues").cloned().unwrap_or(json!([]));
    let (_, root, tree) = core
        .root_of(&commons, &revision)?
        .ok_or_else(|| Error::new("the domain lost the revision"))?;
    let change = {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let head = chain
            .last()
            .ok_or_else(|| Error::new("a chain has genesis"))?;
        state::diff(&head.manifest, &tree)
    };
    let names: Vec<Vec<u8>> = change.iter().map(|(n, _, _)| n.clone()).collect();
    if !me.may_all("propose", &commons, &names) {
        if a.has("if-missing") {
            let view = state.view()?;
            let chain = state.chain(&view, &commons)?;
            let found = state.proposals_for_root(&chain, &commons, &root, Some(&revision));
            return core.say(match found.first() {
                Some(p) => format!("proposal {} proposes {}", hex::short(p), short_rev(&revision)),
                None => format!(
                    "no proposal for {} yet, and `{}` may not propose it: its author runs `ratchet propose` and `ratchet sync`",
                    short_rev(&revision),
                    me.label(&state)
                ),
            });
        }
        let outside: Vec<String> = names
            .iter()
            .filter(|n| !me.may_all("propose", &commons, std::slice::from_ref(n)))
            .take(3)
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect();
        return Err(Error::new(format!(
            "`{}` may not propose this on `{commons}`: outside its grant: {}",
            me.label(&state),
            outside.join(", ")
        )));
    }
    let domain = core.domain_of(&commons)?;
    let before = core.snapshot();
    let mut said = String::new();
    let to = core.target();
    core.publish(&me, &to, |state, signer| {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let head = chain
            .last()
            .ok_or_else(|| Error::new("a chain has genesis"))?;
        if head.manifest.root(Root::Full) != head_root {
            return Err(Error::new(
                "the commons moved while proposing; run it again",
            ));
        }
        if change.is_empty() {
            return Err(Error::new(format!(
                "{} has the tree `{commons}` already has: nothing to propose",
                short_rev(&revision)
            )));
        }
        let link = |p: &Digest| {
            client::json::to_cbor(&json!({
                "proposal": hex::digest(p), "domain": domain, "revision": revision,
                "context": context, "issues": issues,
            }))
        };
        let existing = state
            .proposals_for_root(&chain, &commons, &root, Some(&revision))
            .into_iter()
            .find(|p| state.proposal(p).is_some_and(|(p, _)| p.base == head_root));
        if let Some(p) = existing {
            said = format!(
                "proposal {} already proposes {}",
                hex::short(&p),
                short_rev(&revision)
            );
            if !state.revisions_of(&p).iter().any(|(r, _)| *r == revision) {
                signer.sign(REVISION, link(&p)?, &[p])?;
            }
            return Ok(Vec::new());
        }
        let body = fields([
            (0, Value::Bytes(commons.as_bytes().to_vec())),
            (1, head_root.value()),
            (2, state::rows(&change)),
        ]);
        let size = kernel::cbor::encode(&body).len();
        if size + 1024 > kernel::event::MAX_BODY {
            return Err(Error::new(format!(
                "this change names {} files, {size} bytes encoded: a proposal's body is at most 64 KiB \
                 (formats §3), and its landing's too. Split it into smaller proposals",
                change.len()
            )));
        }
        let p = signer.sign("proposal", body, &[])?;
        signer.sign(REVISION, link(&p)?, &[p])?;
        let keys: Vec<String> = issues
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        said = format!(
            "proposed {} on `{commons}`: {} file(s) from {}{}",
            hex::short(&p),
            change.len(),
            short_rev(&revision),
            if keys.is_empty() {
                String::new()
            } else {
                format!(", linking {}", keys.join(", "))
            }
        );
        Ok(Vec::new())
    })?;
    core.say(said)?;
    core.fire(before, None, None)
}

// ---- rulings

pub(crate) use client::copies::REASON;

fn reason(a: &Args) -> (Digest, Vec<u8>) {
    let text = a
        .opt("m")
        .or(a.opt("message"))
        .unwrap_or("")
        .as_bytes()
        .to_vec();
    (Digest::of(REASON, &text), text)
}

/// Opens the core, joins the remote if pushing, and resolves the proposal named next.
fn here<'a>(ctx: &'a mut Ctx, a: &mut Args, what: &str) -> Result<(Core<'a>, Digest, String)> {
    let mut core = Core::open(ctx, a)?;
    core.pull_for_push()?;
    let commons = core.commons(a);
    let given = a
        .take()
        .ok_or_else(|| Error::new(format!("{what} which proposal? Give its id, or a revision")))?;
    let state = core.load()?;
    let view = state.view()?;
    let chain = state.chain(&view, &commons)?;
    let (id, _) = core.resolve(&state, &chain, &commons, &given)?;
    Ok((core, id, commons))
}

fn sign_ruling(
    core: &mut Core,
    body: Value,
    refers: Digest,
    rd: Digest,
    rt: Vec<u8>,
) -> Result<Option<Digest>> {
    let state = core.load()?;
    let me = core.me(&state)?;
    let before = core.snapshot();
    let to = core.target();
    let ids = core.publish(&me, &to, |_, signer| {
        signer.sign("ruling", body.clone(), &[refers])?;
        Ok(vec![(rd, rt.clone())])
    })?;
    core.fire(before, None, None)?;
    Ok(ids.first().copied())
}

fn rule(ctx: &mut Ctx, mut a: Args, action: &str) -> Result<()> {
    a.only(&["m", "message"])?;
    let (mut core, p, commons) = here(ctx, &mut a, action)?;
    let state = core.load()?;
    let me = core.me(&state)?;
    if !me.may(&format!("rule/{action}"), &commons) {
        return Err(Error::new(format!(
            "`{}` may not {action} on `{commons}`",
            me.label(&state)
        )));
    }
    let author = state.proposal(&p).map(|(_, g)| state.who(&g));
    let (rd, rt) = reason(&a);
    let body = fields([
        (0, Value::Bytes(action.as_bytes().to_vec())),
        (1, Value::Array(vec![Value::Int(0), p.value()])),
        (2, rd.value()),
    ]);
    let seat = me.seat.clone();
    drop(state);
    let id = sign_ruling(&mut core, body, p, rd, rt)?;
    core.say(format!(
        "{action} {} on {} by {seat}",
        id.as_ref().map(hex::short).unwrap_or_default(),
        hex::short(&p)
    ))?;
    if author.as_deref() == Some(seat.as_str()) && action == "approve" {
        core.say(
            "note: this proposal is your voice's, yours or an agent's under your grant; where the rule sets the \
             author apart, your approval doesn't count",
        )?;
    }
    Ok(())
}

/// An obligation on a proposal by name: the charter's, or one an `obligation` event added to it.
fn obligation_on(state: &State, p: Option<&Digest>, name: &str) -> Result<kernel::Obligation> {
    state.obligation_on(p, name).ok_or_else(|| {
        Error::new(format!(
            "no obligation `{name}` in the charter{}",
            if p.is_some() {
                " or added to that proposal"
            } else {
                ""
            }
        ))
    })
}

fn waive(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["obligation", "m", "message"])?;
    let (mut core, p, commons) = here(ctx, &mut a, "waive")?;
    let state = core.load()?;
    let me = core.me(&state)?;
    let ob = obligation_on(
        &state,
        Some(&p),
        a.opt("obligation")
            .ok_or_else(|| Error::new("--obligation"))?,
    )?
    .id;
    if !me.may("rule/waive", &commons) {
        return Err(Error::new(format!(
            "`{}` may not waive on `{commons}`",
            me.seat
        )));
    }
    drop(state);
    let (rd, rt) = reason(&a);
    let body = fields([
        (0, Value::Bytes(b"waive".to_vec())),
        (1, Value::Array(vec![Value::Int(2), p.value(), ob.value()])),
        (2, rd.value()),
    ]);
    sign_ruling(&mut core, body, p, rd, rt)?;
    core.say(format!(
        "waived {} for {}; the waiver is marked on every state it changes",
        hex::short(&ob),
        hex::short(&p)
    ))
}

fn set_aside(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["m", "message"])?;
    let mut core = Core::open(ctx, &a)?;
    core.pull_for_push()?;
    let commons = core.commons(&a);
    let given = a
        .take()
        .ok_or_else(|| Error::new("set aside which event? Give its id"))?;
    let state = core.load()?;
    let me = core.me(&state)?;
    let t = state.event_by_prefix(&given)?;
    if !me.may("rule/set-aside", &commons) {
        return Err(Error::new(format!(
            "`{}` may not set aside on `{commons}`",
            me.seat
        )));
    }
    drop(state);
    let (rd, rt) = reason(&a);
    let body = fields([
        (0, Value::Bytes(b"set-aside".to_vec())),
        (1, Value::Array(vec![Value::Int(3), t.value()])),
        (2, rd.value()),
    ]);
    sign_ruling(&mut core, body, t, rd, rt)?;
    core.say(format!(
        "set aside {}; it stays in the record, marked",
        hex::short(&t)
    ))
}

// ---- evidence

fn evidence(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&[
        "obligation",
        "proposal",
        "result",
        "kind",
        "note",
        "reason",
        "if-missing",
        "reads",
        "reads-from",
    ])?;
    let sub = a
        .take()
        .ok_or_else(|| Error::new("evidence run or evidence record"))?;
    let mut core = Core::open(ctx, &a)?;
    core.pull_for_push()?;
    let commons = core.commons(&a);
    let state = core.load()?;
    let me = core.me(&state)?;
    let ob_name = a
        .opt("obligation")
        .ok_or_else(|| Error::new("--obligation <name>"))?
        .to_string();
    let given = a
        .opt("proposal")
        .map(str::to_string)
        .or_else(|| a.take())
        .unwrap_or_else(|| "HEAD".into());
    let (p, revision) = {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let (p, named) = core.resolve(&state, &chain, &commons, &given)?;
        let revision = match named {
            Some(r) => Some(r),
            None => core.confirmed(&state, &chain, &commons, &p),
        };
        (p, revision)
    };
    let ob = obligation_on(&state, Some(&p), &ob_name)?;
    let ob_id = ob.id;
    let kind = match a.opt("kind") {
        Some(k) => k.to_string(),
        None => ob
            .kinds
            .iter()
            .map(|k| String::from_utf8_lossy(k).into_owned())
            .find(|k| me.may(&format!("evidence/{k}"), &commons))
            .ok_or_else(|| {
                Error::new(format!(
                    "`{}` may give none of the evidence kinds `{ob_name}` takes",
                    me.seat
                ))
            })?,
    };
    let mut patterns: Vec<String> = a.all("reads").into_iter().map(str::to_string).collect();
    if let Some(file) = a.opt("reads-from") {
        let text = std::fs::read_to_string(file)
            .map_err(|e| Error::new(format!("can't read {file}: {e}")))?;
        patterns.extend(
            text.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(str::to_string),
        );
    }
    if patterns.is_empty()
        && me.may(&format!("narrow/{kind}"), &commons)
        && let Some(r) = core
            .toml
            .obligation
            .get(&ob_name)
            .and_then(|t| t.reads.clone())
    {
        patterns = r;
    }
    let reads = crate::core::reads_of(&patterns)?;
    if !reads.is_empty() && !me.may(&format!("narrow/{kind}"), &commons) {
        return Err(Error::new(format!(
            "`{}` may not narrow `{kind}` evidence on `{commons}`: without `narrow/{kind}`, leave out --reads",
            me.seat
        )));
    }
    if a.has("if-missing")
        && state.evidence_on(&p).iter().any(|(l, e)| {
            l.event.under == me.grant
                && e.obligation == ob_id
                && e.outcome != kernel::Outcome::Unable
        })
    {
        return core.say(format!(
            "`{}` already gave evidence on {} toward `{ob_name}`",
            me.seat,
            hex::short(&p)
        ));
    }
    let (result, mut detail) = match sub.as_str() {
        "run" => {
            if a.rest.is_empty() {
                return Err(Error::new("evidence run --obligation O -- <command...>"));
            }
            let revision = revision.clone().ok_or_else(|| {
                Error::new("no revision for that proposal here: fetch it, or name it")
            })?;
            run_in_checkout(&mut core, &commons, &revision, &a.rest)?
        }
        "record" => {
            let result = match a.opt("result") {
                Some("pass") => 0,
                Some("fail") => 1,
                Some("unable") => 2,
                _ => return Err(Error::new("--result pass, fail or unable")),
            };
            if a.opt("reason").is_some() && result != 2 {
                return Err(Error::new("--reason goes with --result unable"));
            }
            let detail = json!({ "recorded": a.opt("result"), "revision": revision, "note": a.opt("note"), "reason": a.opt("reason") });
            if let Some(r) = a.opt("reason") {
                core.say(format!("unable: {r}"))?;
            }
            (result, detail)
        }
        other => return Err(Error::new(format!("no `evidence {other}`: run or record"))),
    };
    if !patterns.is_empty()
        && let Some(o) = detail.as_object_mut()
    {
        o.insert("reads".into(), json!(patterns));
    }
    drop(state);
    let before = core.snapshot();
    let words = ["pass", "fail", "unable"];
    let to = core.target();
    let ids = core.publish(&me, &to, |state, signer| {
        let (body, kept) =
            evidence_body(state, &commons, &p, ob_id, result, &kind, &detail, &reads)?;
        signer.sign("evidence", body, &[p])?;
        Ok(kept)
    })?;
    core.say(format!(
        "{} evidence {} toward `{ob_name}` on {} by {}",
        words
            .get(usize::try_from(result).unwrap_or(2))
            .unwrap_or(&"?"),
        ids.first().map(hex::short).unwrap_or_default(),
        hex::short(&p),
        me.seat
    ))?;
    core.fire(before, None, None)
}

/// Runs a command in a checkout of a revision its domain makes, with the console's stdio. Pass if it
/// exits 0.
fn run_in_checkout(
    core: &mut Core,
    commons: &str,
    revision: &str,
    argv: &[String],
) -> Result<(i64, Json)> {
    let out = core.domain(commons, "checkout", json!({ "revision": revision }))?;
    let dir = out
        .get("dir")
        .and_then(Json::as_str)
        .ok_or_else(|| Error::new("the domain made no checkout"))?
        .to_string();
    let started = std::time::Instant::now();
    let (program, args) = argv.split_first().ok_or_else(|| Error::new("no command"))?;
    let status = std::process::Command::new(program)
        .args(args)
        .current_dir(&dir)
        .status();
    let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let _ = core.domain(commons, "release", json!({ "dir": dir }));
    let (result, exit) = match status {
        Ok(s) if s.success() => (0, s.code()),
        Ok(s) => (1, s.code()),
        Err(_) => (2, None),
    };
    Ok((
        result,
        json!({ "command": argv, "revision": revision, "exit": exit, "ms": ms }),
    ))
}

// ---- status, log

fn status(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    if a.has("machine") {
        return crate::machine::status(ctx, &a);
    }
    a.only(&["all", "json"])?;
    let mut core = Core::open(ctx, &a)?;
    let commons = core.commons(&a);
    let state = core.load()?;
    let as_json = a.has("json");
    if !as_json {
        if !state.described_by(&core.toml) {
            core.say("warning: ratchet.toml doesn't describe this ledger's genesis; it may have been edited after `init`")?;
        }
        if !state.unadmitted.is_empty() {
            core.say(format!(
                "note: {} stored item(s) aren't events here (`ratchet log --all` lists them)",
                state.unadmitted.len()
            ))?;
        }
    }
    let view = state.view()?;
    let chain = state.chain(&view, &commons)?;
    let checks = crate::onto::checks(&state, &chain, &commons);
    let broken = crate::onto::broken(&checks);
    if let Some(given) = a.take() {
        let (id, _) = core.resolve(&state, &chain, &commons, &given)?;
        let s = crate::onto::summary(&core.toml, &state, &view, &chain, &commons, &id)?;
        let checked = s
            .landed
            .as_ref()
            .and_then(|(block, _)| crate::onto::of_block(&checks, block));
        return core.say(if as_json {
            let mut j = s.json();
            if let Some(o) = j.as_object_mut() {
                o.insert("checked".into(), json!(checked));
            }
            j.to_string()
        } else {
            let mut text = s.text();
            if let Some(c) = checked {
                text.push_str(&format!("\n  checked    {c}"));
            }
            text
        });
    }
    let head = chain
        .last()
        .ok_or_else(|| Error::new("a chain has genesis"))?;
    let mut lines = Vec::new();
    let mut all = Vec::new();
    for (id, _, _) in state.proposals(&commons) {
        let s = crate::onto::summary(&core.toml, &state, &view, &chain, &commons, &id)?;
        if (s.landed.is_some() || !s.based) && !a.has("all") {
            continue;
        }
        all.push(s.json());
        let note = match (&s.onto, s.missing.first()) {
            (_, Some(m)) => m.clone(),
            (Some(client::summary::Onto::Lands), None) => "lands on the moved head".into(),
            _ => String::new(),
        };
        lines.push(format!(
            "{}  {:<6}  {:<8}  {}  {}",
            hex::short(&id),
            s.word(),
            s.author,
            s.revision.as_deref().map_or("?", short_rev),
            note
        ));
    }
    if as_json {
        return core.say(json!({ "commons": commons, "height": head.height, "head": head.revision, "broken": broken, "proposals": all }).to_string());
    }
    core.say(format!(
        "`{commons}` at height {} ({})",
        head.height,
        head.revision
            .as_deref()
            .map_or_else(|| "genesis".to_string(), |c| short_rev(c).to_string())
    ))?;
    if let Some(b) = broken {
        core.say(format!("broken: {b}"))?;
    }
    // Why this machine claims no work, where `ratchet-ops` says it is paused.
    if core.installed("ops")
        && let Ok(p) = core.call(
            "ops",
            "query",
            json!({ "method": "paused", "params": {} }),
            &Signing::User,
        )
        && p.get("paused").and_then(Json::as_bool) == Some(true)
    {
        core.say(format!(
            "paused: {}",
            p.get("why").and_then(Json::as_str).unwrap_or("")
        ))?;
    }
    if lines.is_empty() {
        lines.push("no open proposals".into());
    }
    for l in lines {
        core.say(l)?;
    }
    Ok(())
}

/// `check-landed [<block or revision>] [-- <cmd...>]`: runs the commons' check on a landed tree, the
/// head's by default, and records what it found; fails when the check does, once it is recorded.
fn check_landed(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&[])?;
    let mut core = Core::open(ctx, &a)?;
    core.pull_for_push()?;
    let commons = core.commons(&a);
    let (name, argv) = if a.rest.is_empty() {
        crate::onto::after_land_check(&core.toml, &commons)?.ok_or_else(|| {
            Error::new(format!(
                "`{commons}` names no check: set `check_after_land` in [commons.{commons}], or give one after `--`"
            ))
        })?
    } else {
        (a.rest.join(" "), a.rest.clone())
    };
    let state = core.load()?;
    let me = core.me(&state)?;
    if !me.may("order", &commons) || state.is_share(&me.grant) {
        return Err(Error::new(format!(
            "`{}` may not order `{commons}`, so its check wouldn't be read",
            me.label(&state)
        )));
    }
    let (block, onto) = {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let block = match a.take() {
            None => chain.last().cloned(),
            Some(given) => chain
                .iter()
                .rev()
                .find(|b| {
                    hex::digest(&b.id).starts_with(&given)
                        || b.revision.as_deref().is_some_and(|r| r.starts_with(&given))
                })
                .cloned(),
        }
        .filter(|b| b.height > 0)
        .ok_or_else(|| Error::new(format!("no landed block like that on `{commons}`")))?;
        let onto = block
            .report
            .as_ref()
            .and_then(|r| r.proposal)
            .and_then(|p| state.proposal(&p))
            .is_some_and(|(p, _)| {
                chain
                    .get(block.height - 1)
                    .is_some_and(|below| below.manifest.root(Root::Full) != p.base)
            });
        (block, onto)
    };
    drop(state);
    let revision = block
        .revision
        .clone()
        .ok_or_else(|| Error::new("that block names no revision to check out"))?;
    core.say(format!("checking {} with `{name}`", short_rev(&revision)))?;
    let outcome = crate::onto::run(&mut core, &commons, &revision, &argv)?;
    let to = core.target();
    let id = crate::onto::record(&core, &me, &to, &commons, &block, &name, onto, outcome)?;
    let line = crate::onto::said(&name, &block, outcome.0, &id);
    if outcome.0 {
        core.say(line)
    } else {
        Err(Error::new(line))
    }
}
fn log(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["all"])?;
    let mut core = Core::open(ctx, &a)?;
    let commons = core.commons(&a);
    let state = core.load()?;
    let view = state.view()?;
    let chain = state.chain(&view, &commons)?;
    let mut out = vec![format!("ledger {}", hex::digest(&state.lid()))];
    for b in chain.iter().rev() {
        if b.height == 0 {
            out.push("#0  genesis".into());
            continue;
        }
        let proposal = b.report.as_ref().and_then(|r| r.proposal);
        out.push(format!(
            "#{}  block {}  {}  {:<11}  {}",
            b.height,
            hex::short(&b.id),
            b.revision.as_deref().map_or("?", short_rev),
            view.status(&b.id),
            proposal.map_or_else(
                || "no proposal".to_string(),
                |p| format!("proposal {}", hex::short(&p))
            )
        ));
    }
    out.push(format!("{} events", state.events.len()));
    if a.has("all") {
        out.extend(
            state
                .charter
                .describe()
                .into_iter()
                .map(|l| format!("  {l}")),
        );
        for l in &state.events {
            out.push(format!(
                "  {} {:<16} seq {:<3} by {}",
                hex::short(&l.id),
                l.event.kind,
                l.event.seq,
                state.who(&l.event.under)
            ));
        }
        for (path, why) in &state.unadmitted {
            out.push(format!("  not here: {path}: {why}"));
        }
    }
    for line in out {
        core.say(line)?;
    }
    Ok(())
}

// ---- land, observe, checkpoint

/// An empty charter block (a checkpoint, blocks §3) pinning each commons' head, with the given blocks
/// standing in for heads not yet held.
fn checkpoint_body(
    state: &State,
    view: &kernel::View,
    newer: &[(String, Digest)],
) -> Result<Value> {
    let prev = view
        .charter()
        .last()
        .copied()
        .unwrap_or_else(|| state.lid());
    let mut pins = kernel::cbor::Map::new();
    for c in &state.charter.commons {
        let pin = match newer.iter().find(|(n, _)| n == c) {
            Some((_, b)) => *b,
            None => state
                .chain(view, c)?
                .last()
                .map(|b| b.id)
                .ok_or_else(|| Error::new("a chain has genesis"))?,
        };
        pins.insert(Value::Bytes(c.as_bytes().to_vec()), pin.value());
    }
    Ok(fields([
        (0, prev.value()),
        (1, Value::Array(Vec::new())),
        (2, state.charter.root().value()),
        (3, Value::Null),
        (4, Value::Map(pins)),
    ]))
}

fn checkpoint(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&[])?;
    let core = Core::open(ctx, &a)?;
    let state = core.load()?;
    let me = core.me(&state)?;
    if !me.may("order", "charter") {
        return Err(Error::new(format!(
            "`{}` may not order the charter",
            me.seat
        )));
    }
    let to = Target {
        remote: Some(core.push.clone().unwrap_or_else(|| core.toml.remote())),
        also: Vec::new(),
    };
    let ids = core.publish(&me, &to, |state, signer| {
        let view = state.view()?;
        signer.sign("charter", checkpoint_body(state, &view, &[])?, &[])?;
        Ok(Vec::new())
    })?;
    ctx_say(
        core,
        format!(
            "checkpoint {}: every block below it is final",
            ids.first().map(hex::short).unwrap_or_default()
        ),
    )
}

fn ctx_say(mut core: Core, line: String) -> Result<()> {
    core.say(line)
}

/// A landing, as planned on one state: the head it goes on, and for a head that moved since the
/// proposal's base, the names its change sets and the root the landed tree must have.
struct Plan {
    head: Digest,
    onto: Option<(String, Vec<Vec<u8>>, Digest)>,
}

/// How many times a landing plans again when another lands first.
const LAND_TRIES: usize = 5;

fn land(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["local", "checkpoint", "ff-only", "no-check"])?;
    let local = a.has("local");
    let checkpoint = a.has("checkpoint");
    let mut core = Core::open(ctx, &a)?;
    let remote = if local {
        None
    } else {
        Some(core.push.clone().unwrap_or_else(|| core.toml.remote()))
    };
    let commons = core.commons(&a);
    let ff_only = a.has("ff-only") || crate::onto::fast_forward_only(&core.toml, &commons);
    let check = if a.has("no-check") {
        None
    } else {
        crate::onto::after_land_check(&core.toml, &commons)?
    };
    let given = a.take().ok_or_else(|| Error::new("land which proposal?"))?;
    if let Some(r) = &remote {
        publish::pull(&core.store, r)?;
    }
    let before = core.snapshot();
    let mut landed_as = None;
    for attempt in 0..LAND_TRIES {
        // Another landing went first: what it made is on the remote.
        if attempt > 0
            && let Some(r) = &remote
        {
            publish::pull(&core.store, r)?;
        }
        let state = core.load()?;
        let me = core.me(&state)?;
        if !me.may("order", &commons) {
            return Err(Error::new(format!(
                "`{}` may not order `{commons}`",
                me.seat
            )));
        }
        if checkpoint && (local || !me.may("order", "charter")) {
            return Err(Error::new(
                "--checkpoint needs `order charter`, and a push: a checkpoint made apart could fork the charter",
            ));
        }
        let (p, revision, plan) = {
            let view = state.view()?;
            let chain = state.chain(&view, &commons)?;
            let (p, _) = core.resolve(&state, &chain, &commons, &given)?;
            if state.landing(&view, &chain, &p).is_some() {
                return Err(Error::new(format!("{} has landed already", hex::short(&p))));
            }
            let revision = core
                .confirmed(&state, &chain, &commons, &p)
                .ok_or_else(|| {
                    Error::new("no revision here has that proposal's tree: fetch it first")
                })?;
            let plan = plan_landing(&state, &view, &chain, &commons, &p, &me, ff_only)?;
            (p, revision, plan)
        };
        drop(state);
        // What the store moves with the block; onto a moved head, the domain makes the landing's
        // revision first, and it must have exactly the tree the block says.
        let (landing, also) = match (&plan.onto, &remote) {
            (None, None) => (revision.clone(), Vec::new()),
            (onto, r) => {
                let mut params = json!({ "revision": revision, "proposal": hex::digest(&p) });
                if let Some(o) = params.as_object_mut() {
                    match r {
                        Some(r) => o.insert("remote".into(), json!(r)),
                        None => o.insert("local".into(), json!(true)),
                    };
                    if let Some((head_rev, names, _)) = onto {
                        o.insert("onto".into(), json!(head_rev));
                        let names: Vec<String> = names.iter().map(|n| hex::encode(n)).collect();
                        o.insert("names".into(), json!(names));
                    }
                }
                let prep = core.domain(&commons, "prepare-landing", params)?;
                let landing = match onto {
                    None => revision.clone(),
                    Some((_, _, want)) => {
                        let made = prep
                            .get("revision")
                            .and_then(Json::as_str)
                            .ok_or_else(|| {
                                Error::new(
                                    "the domain made no revision for a landing onto the head",
                                )
                            })?
                            .to_string();
                        let root = core.root_of(&commons, &made)?.map(|(_, root, _)| root);
                        if root != Some(*want) {
                            return Err(Error::new(format!(
                                "the domain's landing {} doesn't have the head's tree with exactly the proposal's change; nothing was landed",
                                short_rev(&made)
                            )));
                        }
                        made
                    }
                };
                let also = prep
                    .get("updates")
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|u| {
                                Some(Update {
                                    name: u.get("name")?.as_str()?.to_string(),
                                    to: u.get("to")?.as_str()?.to_string(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                (landing, if r.is_some() { also } else { Vec::new() })
            }
        };
        let to = Target {
            remote: remote.clone(),
            also,
        };
        let mut said = String::new();
        let mut made = None;
        let mut moved = false;
        core.publish(&me, &to, |state, signer| {
            let view = state.view()?;
            let chain = state.chain(&view, &commons)?;
            let head = chain
                .last()
                .ok_or_else(|| Error::new("a chain has genesis"))?;
            // Another landing went first: plan again on the head it made.
            if head.id != plan.head {
                moved = true;
                return Ok(Vec::new());
            }
            moved = false;
            let (proposal, _) = state
                .proposal(&p)
                .ok_or_else(|| Error::new("the proposal is gone"))?;
            let height = head.height + 1;
            let judged = view
                .judge_made(&p, Some(height), &me.grant)
                .ok_or_else(|| Error::new("the kernel can't judge it here"))?;
            if !judged.open {
                let s = Summary::of(state, &view, &chain, &commons, &p)?;
                return Err(Error::new(format!(
                    "its decision is closed, so a block would be unmatched:\n{}",
                    s.text()
                )));
            }
            let target = head
                .manifest
                .apply(&proposal.change)
                .ok_or_else(|| Error::new("its change doesn't apply"))?;
            let body = report_body(
                &commons,
                head,
                &proposal.change,
                &target,
                Some(&landing),
                Some(p),
            );
            let id = signer.sign("block", body, &[p])?;
            let block = kernel::Report {
                commons: commons.as_bytes().to_vec(),
                height: u64::try_from(height).unwrap_or(u64::MAX),
                prev: head.id,
                change: Vec::new(),
                root: target.root(Root::Full),
                outside: Some(landing.as_bytes().to_vec()),
                proposal: None,
            }
            .id();
            made = Some(block);
            said = format!(
                "landed {} as block {} at height {height}{}",
                hex::short(&p),
                hex::short(&id),
                if plan.onto.is_some() {
                    format!(
                        ", onto the moved head: {} with exactly its change",
                        short_rev(&landing)
                    )
                } else {
                    String::new()
                }
            );
            if checkpoint {
                let c = signer.sign(
                    "charter",
                    checkpoint_body(state, &view, &[(commons.clone(), block)])?,
                    &[],
                )?;
                said.push_str(&format!(
                    "; checkpoint {} pins it, so its status is final",
                    hex::short(&c)
                ));
            }
            Ok(Vec::new())
        })?;
        if moved {
            continue;
        }
        core.say(said)?;
        landed_as = Some((p, revision, landing, made, plan.onto.is_some(), me));
        break;
    }
    let Some((p, revision, landing, block_id, onto, me)) = landed_as else {
        return Err(Error::new(format!(
            "`{commons}` kept moving under the landing ({LAND_TRIES} tries); nothing was landed. Try again"
        )));
    };
    let applied = core.domain(&commons, "apply-landing", json!({ "revision": landing }))?;
    if let Some(text) = applied.get("said").and_then(Json::as_str) {
        let text = match &remote {
            Some(r) => format!("{text}, here and on {r}"),
            None => text.to_string(),
        };
        core.say(text)?;
    }
    // The tree a landing onto a moved head made was never tested as a whole: check it, if the commons
    // names a check, and record what it found where everyone sees it.
    if onto && let Some((name, argv)) = &check {
        let block = {
            let state = core.load()?;
            let view = state.view()?;
            let chain = state.chain(&view, &commons)?;
            chain.into_iter().find(|b| Some(b.id) == block_id)
        };
        if let Some(block) = block {
            core.say(format!(
                "checking the landed tree with `{name}`: {}",
                argv.join(" ")
            ))?;
            let outcome = crate::onto::run(&mut core, &commons, &landing, argv)?;
            let to = Target {
                remote: remote.clone(),
                also: Vec::new(),
            };
            let id = crate::onto::record(&core, &me, &to, &commons, &block, name, true, outcome)?;
            core.say(crate::onto::said(name, &block, outcome.0, &id))?;
        }
    }
    let landed = {
        let state = core.load()?;
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let s = Summary::of(&state, &view, &chain, &commons, &p)?;
        json!({
            "commons": commons, "proposal": s.json(), "block": block_id.as_ref().map(hex::digest),
            "revision": landing, "proposed": revision, "onto": onto,
        })
    };
    core.fire(before, Some(landed), None)
}

/// Plans a landing on the head: onto the proposal's own base, or, unless the commons lands
/// fast-forward only, onto a head that moved since, when no name its change sets moved there and its
/// decision is open on the landed tree.
fn plan_landing(
    state: &State,
    view: &kernel::View,
    chain: &[BlockInfo],
    commons: &str,
    p: &Digest,
    me: &Me,
    ff_only: bool,
) -> Result<Plan> {
    let head = chain
        .last()
        .ok_or_else(|| Error::new("a chain has genesis"))?;
    let (proposal, _) = state
        .proposal(p)
        .ok_or_else(|| Error::new("the proposal is gone"))?;
    if proposal.base == head.manifest.root(Root::Full) {
        return Ok(Plan {
            head: head.id,
            onto: None,
        });
    }
    if ff_only {
        return Err(Error::new(format!(
            "`{commons}` has moved since {} was proposed, and lands fast-forward only here: rebase, propose again, and land that",
            hex::short(p)
        )));
    }
    let (base, _) = state.proposed(chain, proposal).ok_or_else(|| {
        Error::new(format!(
            "{}'s base is no longer on `{commons}`'s chain: propose it again from the head",
            hex::short(p)
        ))
    })?;
    let overlap = client::summary::overlap(&base.manifest, &head.manifest, &proposal.change);
    if !overlap.is_empty() {
        let mut names: Vec<String> = overlap.iter().take(20).cloned().collect();
        if overlap.len() > 20 {
            names.push(format!("and {} more", overlap.len() - 20));
        }
        return Err(Error::new(format!(
            "`{commons}` has moved since {} was proposed, and what landed since changed {} of the names it changes: {}. \
             Its author rebases onto the new head and proposes again",
            hex::short(p),
            overlap.len(),
            names.join(", ")
        )));
    }
    let target = head.manifest.apply(&proposal.change).ok_or_else(|| {
        Error::new("its change doesn't apply to the head, though no name it sets moved")
    })?;
    let judged = view
        .judge_made(p, Some(head.height + 1), &me.grant)
        .ok_or_else(|| Error::new("the kernel can't judge it here"))?;
    if !judged.open {
        let s = Summary::of(state, view, chain, commons, p)?;
        let why = match &s.onto {
            Some(o) => o.text(commons),
            None => "its decision is closed on the landed tree".into(),
        };
        return Err(Error::new(format!(
            "`{commons}` has moved since {} was proposed; its change doesn't overlap, but a block landing it \
             there would be unmatched: {why}",
            hex::short(p)
        )));
    }
    let head_rev = head.revision.clone().ok_or_else(|| {
        Error::new(format!(
            "`{commons}`'s head names no revision for its domain to land onto"
        ))
    })?;
    Ok(Plan {
        head: head.id,
        onto: Some((
            head_rev,
            proposal.change.iter().map(|(n, _, _)| n.clone()).collect(),
            target.root(Root::Full),
        )),
    })
}

fn observe(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&[])?;
    let mut core = Core::open(ctx, &a)?;
    core.pull_for_push()?;
    let commons = core.commons(&a);
    let revision = match a.take() {
        Some(r) => r,
        None => core
            .domain(&commons, "head", json!({}))?
            .get("revision")
            .and_then(Json::as_str)
            .map(str::to_string)
            .ok_or_else(|| Error::new("the domain has no revision for this commons"))?,
    };
    let state = core.load()?;
    let me = core.me(&state)?;
    if !me.may("order", &commons) {
        return Err(Error::new(format!(
            "`{}` may not order `{commons}`",
            me.seat
        )));
    }
    drop(state);
    let before = core.snapshot();
    let to = core.target();
    let said = report_revision(&mut core, &me, &commons, &revision, &to)?;
    core.say(said)?;
    core.fire(before, None, None)
}

// ---- proofs

fn prove(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["out"])?;
    let out_name = a.opt("out").map(str::to_string);
    let (mut core, p, commons) = here(ctx, &mut a, "prove")?;
    let state = core.load()?;
    let view = state.view()?;
    let chain = state.chain(&view, &commons)?;
    // A landed decision is proved from the first pin at or above its block, if a charter block pins one,
    // else its landing report, the kernel's; one that stands, from everything known here (P416, P422).
    let anchors: Vec<Digest> = match state.landed_anchor(&view, &chain, &p) {
        Some(anchor) => vec![anchor],
        None => {
            let mut f = state.frontier();
            f.sort();
            if f.len() > proof::MAX_ANCHORS {
                return Err(Error::new(
                    "more than 64 events are unreferenced here; land or sync first",
                ));
            }
            f
        }
    };
    let bytes = proof::prove(&state.ledger, &anchors, &Question::Decision(p), &[])
        .map_err(|e| Error::new(format!("no proof can be made: {e:?}")))?;
    let cwd = core.ctx.env.cwd.clone();
    let out = match out_name {
        Some(o) => cwd.join(o),
        None => cwd.join(format!("ratchet-{}.proof", hex::short(&p))),
    };
    std::fs::write(&out, &bytes)?;
    let outcome = Checker::new(state.lid(), None, None, None).check(&bytes);
    core.say(format!("wrote {} ({} bytes)", out.display(), bytes.len()))?;
    core.say(describe_outcome(&outcome))
}

fn judgment_line(j: &proof::Judgment) -> String {
    let states: Vec<String> = j
        .obligations
        .iter()
        .map(|(id, b)| {
            let name = ["unmet", "met", "refuted", "disputed", "waived", "unknown"];
            let s = b
                .state
                .and_then(|s| name.get(usize::from(s)))
                .unwrap_or(&"doesn't bind");
            format!("{} {s}", hex::short(id))
        })
        .collect();
    format!(
        "{}{}",
        if j.open { "open" } else { "closed" },
        if states.is_empty() {
            String::new()
        } else {
            format!(", obligations: {}", states.join(", "))
        }
    )
}

fn describe_outcome(outcome: &Checked) -> String {
    match outcome {
        Checked::Accepted(answer) => {
            let said = match &answer.said {
                Said::Decision { ruled, .. } => match ruled.as_ref() {
                    Side::Landed {
                        by,
                        settled,
                        judgment,
                    } => format!(
                        "landed by {} ({}): {}",
                        hex::short(by),
                        if *settled {
                            "final"
                        } else {
                            "provisional: no charter block pins it yet"
                        },
                        judgment_line(judgment)
                    ),
                    Side::Stands(j) => format!("not landed; where it stands: {}", judgment_line(j)),
                },
                other => format!("{other:?}"),
            };
            format!(
                "accepted by proof::Checker on line {} under kernel version {}: {said}",
                hex::short(&answer.line),
                answer.version
            )
        }
        Checked::Refused(r) => format!("refused: {}", r.name()),
        Checked::Held(v) => format!("held: it needs kernel version {v}"),
    }
}

fn check_proof(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["ledger"])?;
    let file = a.take().ok_or_else(|| Error::new("check-proof <file>"))?;
    let bytes = std::fs::read(ctx.env.cwd.join(&file))?;
    let ledger = match a.opt("ledger") {
        Some(l) => {
            hex::parse_digest(l).ok_or_else(|| Error::new("--ledger takes a ledger id in hex"))?
        }
        None => match Core::open(ctx, &a).and_then(|c| c.load()) {
            Ok(state) => state.lid(),
            Err(_) => {
                let Ok(Value::Map(mut m)) = kernel::cbor::decode(&bytes) else {
                    return Err(Error::new("not a proof"));
                };
                let Some(Value::Bytes(g)) = m.take(1) else {
                    return Err(Error::new("not a proof"));
                };
                ctx.say("note: no ledger here or given, so the proof's own genesis is trusted: this checks only that it is consistent")?;
                Digest::of(kernel::id::GENESIS, &g)
            }
        },
    };
    let outcome = Checker::new(ledger, None, None, None).check(&bytes);
    let accepted = matches!(outcome, Checked::Accepted(_));
    ctx.say(describe_outcome(&outcome))?;
    if accepted {
        Ok(())
    } else {
        Err(Error::new("the proof was not accepted"))
    }
}

// ---- sync

fn sync(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["pull-only"])?;
    let mut core = Core::open(ctx, &a)?;
    let remote = a.take().unwrap_or_else(|| core.toml.remote());
    let count = |core: &Core| -> Result<usize> {
        Ok(match core.store.local()? {
            Some(h) => core.store.listing(&h)?.len(),
            None => 0,
        })
    };
    let before_n = count(&core)?;
    // What the remote held before: a push that brought it something new is news to others.
    let theirs_n = match core.store.fetch(&remote)? {
        Some(v) => core.store.listing(&v)?.len(),
        None => 0,
    };
    let before = core.snapshot();
    // The shares held before, so a share for a key from a seat it doesn't speak for is noted once, at the
    // sync that brings it (P439).
    let held: BTreeSet<Digest> = core
        .load()
        .map(|s| {
            s.events
                .iter()
                .filter(|l| matches!(l.event.body, kernel::Body::Share(_)))
                .map(|l| l.id)
                .collect()
        })
        .unwrap_or_default();
    let head = if a.has("pull-only") {
        publish::pull(&core.store, &remote)?
    } else {
        publish::sync(&core.store, &remote)?
    };
    let after_n = count(&core)?;
    match head {
        None => core.say(format!("neither this clone nor {remote} has a ledger yet")),
        Some(_) => {
            core.say(format!(
                "synced with {remote}: {after_n} stored item(s), {} new here",
                after_n.saturating_sub(before_n)
            ))?;
            for note in stuck_keys(&core)? {
                core.say(note)?;
            }
            for note in other_seats(&core, &held)? {
                core.say(note)?;
            }
            let pushed = !a.has("pull-only");
            let sent = pushed && after_n != theirs_n;
            let synced = json!({
                "remote": remote, "before": before_n, "after": after_n, "pushed": pushed, "sent": sent,
                "received": after_n != before_n,
            });
            // What hooks sign after a sync goes where the sync went, as bindings of new proposals.
            if pushed && core.push.is_none() {
                core.push = Some(remote.clone());
            }
            core.fire(before, None, Some(synced))
        }
    }
}

/// `ratchet unshare <share> [--honor all|own|none]`: revokes a share from now on (formats §4, P420). It is
/// signed under the user's key's live grant above the share, on its path from its seat, as the kernel reads
/// it, the one nearest the seat where the key holds several, whichever grant the key signs other work under
/// (P427); refused where the key holds none, as the kernel would admit the `unshare` and end nothing
/// ([`State::unshare_honoring`]). By default it honors the
/// last event of each chain under the share and below it, so what was signed there stands, and nothing signed
/// after it counts; that is refused where its body would be past what the kernel reads, naming `--honor own`,
/// the share's own chain alone, and `--honor none`, nothing (P423). A member frees a stuck key with it, or
/// takes a share out of a key's way (P412, P413).
fn unshare(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["honor"])?;
    let honor = Honor::parse(a.opt("honor").unwrap_or("all"))?;
    let mut core = Core::open(ctx, &a)?;
    core.pull_for_push()?;
    let given = a
        .take()
        .ok_or_else(|| Error::new("unshare which share? Give its id"))?;
    let state = core.load()?;
    let share = state.event_by_prefix(&given)?;
    let key = core.user_key()?;
    let public = key.public()?;
    let view = state.view()?;
    // Where the key speaks for a seat, only its grants under that seat (P439).
    let seat = core.seat_for(&state, &public, true)?;
    // Each of the key's live grants above the share may revoke it, not only the one it signs other work
    // under, its newest share (R6-5 of K1's sixth round).
    let me = match state
        .grants_above_as(&view, &public, &share, seat.as_ref())?
        .first()
    {
        Some(grant) => Me::under(&state, key, *grant)?,
        None => {
            let who = core
                .me(&state)
                .map_or_else(|_| format!("key `{}`", key.name()), |m| m.label(&state));
            return Err(Error::new(format!(
                "{who} isn't above share {}, and holds no live grant that is: only a grant on its path, the seat \
                 that made it or a share between, may revoke it, and an `unshare` by any other would be admitted \
                 and end nothing (formats §4, decisions P393, P420, P427)",
                hex::short(&share)
            )));
        }
    };
    drop(view);
    let (_, chains) = state.unshare_honoring(&me.grant, &share, honor)?;
    let label = me.label(&state);
    let short = hex::short(&share);
    let live = state.view().is_ok_and(|v| v.live(&share));
    drop(state);
    if !live {
        core.say(format!(
            "note: share {short} is cut or ended already, or isn't live on this line; this is another cut"
        ))?;
    }
    let honoring = match honor {
        Honor::All => format!(
            "honoring the last event of each of {chains} chain(s) under it and below it, so what they signed \
             stands and nothing signed after counts (decisions P420)"
        ),
        Honor::Own => format!(
            "honoring the last event of its own chain alone ({chains} chain(s)), so what it signed stands and \
             everything signed under a share below it is dropped (decisions P420, P423)"
        ),
        Honor::None => String::from(
            "honoring nothing, so everything signed under it and below it is dropped (decisions P420, P423)",
        ),
    };
    core.say(format!(
        "signing unshare as {label}: share {short}, {honoring}"
    ))?;
    let before = core.snapshot();
    let to = core.target();
    let ids = core.publish(&me, &to, |state, signer| {
        let (body, _) = state.unshare_honoring(&me.grant, &share, honor)?;
        signer.sign("unshare", body, &[share])?;
        Ok(Vec::new())
    })?;
    core.fire(before, None, None)?;
    core.say(format!(
        "unshare {} of share {short} by {}",
        ids.first().map(hex::short).unwrap_or_default(),
        me.seat
    ))
}

/// For a sync: each agent's key the client would sign nothing for, though a live share of it has events
/// left, with the share in the way and what a member can do (P414, I4 of K1's fourth round). A key whose
/// shares have all run out is done, not stuck, and nothing is said of it.
fn stuck_keys(core: &Core) -> Result<Vec<String>> {
    let state = core.load()?;
    let Ok(view) = state.view() else {
        return Ok(Vec::new());
    };
    let mut notes = Vec::new();
    // Where this machine names the seat a key speaks for, its choice there (P439); every key's read together,
    // in one pass and one reach (P440).
    let mut keys = Vec::new();
    let settings = match core.seats_for(&state, &state.share_keys()) {
        Ok(settings) => settings,
        // The seats file can't be read: no key's choice is read as unset (P448).
        Err(why) => return Ok(vec![format!("note: {why}")]),
    };
    for (key, seat) in settings {
        match seat {
            Ok(seat) => keys.push((key, seat)),
            Err(why) => notes.push(format!("note: {why}")),
        }
    }
    for ((key, _), choice) in keys.iter().zip(state.key_choices(&view, &keys)) {
        if !choice.stuck() {
            continue;
        }
        let who = format!("agent key {}", client::keys::public_text(key));
        if let Some(why) = choice.refusal(&who) {
            notes.push(format!("note: {why}"));
        }
    }
    Ok(notes)
}

/// For a sync: each share this sync brought for a key that speaks for a seat on this machine, from another
/// seat, which the client never signs its work under (P439). Each is said once, at the sync that brings it.
fn other_seats(core: &Core, held: &BTreeSet<Digest>) -> Result<Vec<String>> {
    let state = core.load()?;
    let Ok(view) = state.view() else {
        return Ok(Vec::new());
    };
    let mut notes = Vec::new();
    // A seats file that can't be read is noted once, by the stuck keys' notes (P448).
    let Ok(settings) = core.seats_for(&state, &state.share_keys()) else {
        return Ok(Vec::new());
    };
    let keys: Vec<(kernel::PublicKey, Digest)> = settings
        .into_iter()
        .filter_map(|(key, seat)| seat.ok().flatten().map(|seat| (key, seat)))
        .collect();
    let publics: Vec<kernel::PublicKey> = keys.iter().map(|(k, _)| *k).collect();
    for ((key, seat), ever) in keys.iter().zip(state.shares_ever_of(&view, &publics)) {
        let (key, seat) = (*key, *seat);
        for s in ever.into_iter().filter(|s| s.live) {
            if s.seat == seat || held.contains(&s.id) {
                continue;
            }
            notes.push(format!(
                "note: a share for agent key {}, {}, from seat {}, which it doesn't speak for: its seat setting \
                 here names `{}`, so the client never signs its work under it, and the share never takes the \
                 key (decisions P439)",
                client::keys::public_text(&key),
                hex::short(&s.id),
                state.who(&s.id),
                state.who(&seat),
            ));
        }
    }
    Ok(notes)
}

/// For `ratchet plugins`: what each plugin a repository can run says of itself.
pub(crate) fn plugin_rows(core: &mut Core) -> Vec<String> {
    let mut names: Vec<String> = core.toml.plugins.keys().cloned().collect();
    for (n, _) in client::host::all_on_path(core.ctx.env.var("PATH")) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let mut rows = Vec::new();
    for name in names {
        let configured = core.toml.plugins.contains_key(&name);
        let row = match core.describe(&name) {
            Ok(d) => format!(
                "{name:<10} protocol {}  {:<8} {:<20} commands: {}  hooks: {}{}",
                d.protocol,
                d.version,
                d.roles.join(","),
                d.commands
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
                d.hooks.join(" "),
                if configured {
                    ""
                } else {
                    "  (on the PATH, not in [plugins])"
                }
            ),
            Err(e) => format!("{name:<10} unavailable: {e}"),
        };
        rows.push(row);
    }
    if rows.is_empty() {
        rows.push(
            "no plugins: name them in [plugins] of ratchet.toml, or put ratchet-<name> on the PATH"
                .into(),
        );
    }
    rows
}

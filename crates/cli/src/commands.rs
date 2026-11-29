//! The commands.

use crate::args::Args;
use crate::constitution::{self, Toml, fields};
use crate::git::Git;
use crate::keys::{self, Key, Pick};
use crate::publish::{self, Target};
use crate::sign::Me;
use crate::state::{self, BlockInfo, GIT_COMMIT, State, short_commit};
use crate::summary::Summary;
use crate::{Ctx, Error, Result, hex, manifest, store};
use kernel::cbor::Value;
use kernel::proof::{self, Checker, Outcome as Checked, Question, Said, Side};
use kernel::{Digest, Genesis, Root};
use std::path::{Path, PathBuf};

pub(crate) const USAGE: &str = "\
ratchet: a first trial of Ratchet's software domain, on git, GitHub and Linear (crates/cli/README.md)

  key new [--name N]                       make an Ed25519 key file in your config directory
  key show [--name N]                      print a key's public half
  init --template                          write a default ratchet.toml for a code repository
  init [--new-nonce]                       turn ratchet.toml into the ledger's genesis, and import the branch
  propose [<rev>] [--title T]              propose a commit (default HEAD) against the commons' head
  approve <proposal> [-m R]                sign an approval;  also: veto, waive --obligation O, set-aside <event>
  evidence run --obligation O -- <cmd...>  run a command in a temporary worktree of the proposal's commit, sign the result
  evidence record --obligation O --result pass|fail|unable [--guard-workflow F]   sign a result found elsewhere (CI)
  status [<proposal>]                      the kernel's decision, and what is missing
  land <proposal>                          report the block, and fast-forward the branch to the proposal's commit
  observe [<rev>]                          report the block for where the branch is now
  checkpoint                               pin every commons' head with an empty charter block, so it is final
  log                                      the commons' chain of blocks
  prove <proposal> [--out F]               write a proof of the decision that proof::Checker accepts
  check-proof <file> [--ledger ID]         check a proof without the ledger
  sync [<remote>] [--pull-only]            fetch the remote's events, join them, push
  github status|comment --pr N | --sha S   mirror a proposal's status to GitHub
  github refresh                           the same for every open pull request
  github init-workflow                     write .github/workflows/ratchet.yml
  linear link <proposal> <KEY>|--from-text T   link Linear issues
  linear sync [--dry-run]                  comment each linked issue's status; move landed ones

A proposal is named by its event id (10 hex digits are enough), a commit or a branch.
Every command takes -C <dir>, --key <name|path> or --key-env <VAR>, and --commons <name>.
Signing commands keep events in this clone unless --push <remote>; `land` pushes unless --local.";

/// A repository with ratchet in it.
pub(crate) struct Repo {
    pub(crate) git: Git,
    pub(crate) top: PathBuf,
    pub(crate) toml: Toml,
}

impl Repo {
    pub(crate) fn open(ctx: &Ctx) -> Result<Repo> {
        let git = Git::new(&ctx.cwd);
        let top = git.toplevel()?;
        let path = top.join(constitution::FILE);
        let text = std::fs::read_to_string(&path).map_err(|_| {
            Error::new(format!(
                "no {} at {}: run `ratchet init --template`",
                constitution::FILE,
                top.display()
            ))
        })?;
        Ok(Repo {
            git: Git::new(&top),
            top,
            toml: Toml::parse(&text)?,
        })
    }

    pub(crate) fn load(&self) -> Result<State> {
        State::load(&self.git, &self.toml, None)
    }

    /// With `--push <remote>`, joins the remote's events first, so a proposal named there is found here.
    pub(crate) fn pull_for(&self, a: &Args) -> Result<()> {
        if let Some(remote) = a.opt("push") {
            publish::pull(&self.git, remote)?;
        }
        Ok(())
    }
}

/// The state, its line, a commons and its chain, all at once.
pub(crate) struct Here {
    pub(crate) state: State,
    pub(crate) commons: String,
}

impl Here {
    pub(crate) fn chain(&self) -> Result<Vec<BlockInfo>> {
        let view = self.state.view()?;
        self.state.chain(&view, &self.commons)
    }

    pub(crate) fn summary(&self, id: &Digest) -> Result<Summary> {
        let view = self.state.view()?;
        let chain = self.state.chain(&view, &self.commons)?;
        Summary::of(&self.state, &view, &chain, &self.commons, id)
    }
}

pub(crate) fn commons_of(a: &Args, toml: &Toml) -> String {
    a.opt("commons")
        .map_or_else(|| toml.default_commons(), str::to_string)
}

fn pick(a: &Args) -> Pick {
    Pick {
        key: a.opt("key").map(str::to_string),
        env: a.opt("key-env").map(str::to_string),
    }
}

pub(crate) fn me(ctx: &Ctx, a: &Args, state: &State) -> Result<Me> {
    Me::find(state, keys::load(ctx, &pick(a))?)
}

/// Where signed events go: `--push <remote>`, else this clone.
pub(crate) fn target(a: &Args) -> Target {
    Target {
        remote: a.opt("push").map(str::to_string),
        branch: None,
    }
}

pub(crate) fn run(raw: &[String], ctx: &mut Ctx) -> Result<()> {
    let mut a = Args::parse(raw)?;
    if let Some(dir) = a.opt("C") {
        let dir = Path::new(dir);
        ctx.cwd = if dir.is_absolute() {
            dir.to_path_buf()
        } else {
            ctx.cwd.join(dir)
        };
    }
    let Some(cmd) = a.take() else {
        return ctx.say(USAGE);
    };
    match cmd.as_str() {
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
        "observe" => observe(ctx, a),
        "checkpoint" => checkpoint(ctx, a),
        "log" => log(ctx, a),
        "prove" => prove(ctx, a),
        "check-proof" => check_proof(ctx, a),
        "sync" => sync(ctx, a),
        "github" => crate::github::run(ctx, a),
        "linear" => crate::linear::run(ctx, a),
        other => Err(Error::new(format!(
            "no command `{other}`; see `ratchet help`"
        ))),
    }
}

// ---- keys

fn key(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["name"])?;
    let sub = a.take().unwrap_or_else(|| "show".into());
    let name = a.opt("name").unwrap_or("default").to_string();
    match sub.as_str() {
        "new" => {
            let key = Key::generate(&name)?;
            let repo = Git::new(&ctx.cwd).toplevel().ok();
            let path = keys::write_new(ctx, &key, repo.as_deref())?;
            ctx.say(format!("public key: {}", key.public_text()?))?;
            ctx.say(format!("key file:   {}", path.display()))?;
            ctx.say("Send the public key to whoever writes ratchet.toml. Keep the file private; it signs as you.")
        }
        "show" => {
            let mut p = pick(&a);
            if a.has("name") {
                p.key = Some(name);
            }
            let key = keys::load(ctx, &p)?;
            ctx.say(key.public_text()?)
        }
        other => Err(Error::new(format!("no `key {other}`: new or show"))),
    }
}

// ---- init

fn explain_refused(toml: &Toml) -> String {
    let mut why = vec![
        "the kernel refuses this genesis: it couldn't be adopted (judging §7). Common reasons:"
            .to_string(),
    ];
    // Only obligations on the charter itself need two voices that may waive them (judging §7, as the
    // kernel reads it).
    for (name, ob) in toml
        .obligation
        .iter()
        .filter(|(_, o)| o.commons == "charter")
    {
        let waivers = toml
            .seat
            .iter()
            .filter(|s| {
                s.caps.iter().any(|c| {
                    let mut w = c.split_whitespace();
                    let (act, com) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
                    (act == "rule/waive" || act == "rule/*" || act == "*")
                        && (com == ob.commons || com == "*")
                })
            })
            .count();
        if waivers < 2 {
            why.push(format!(
                "  - obligation `{name}`: {waivers} seat(s) may waive it; it takes two, so no one voice holds the only way past it"
            ));
        }
    }
    why.push("  - some seat must hold `order charter` and `propose charter`, and the charter's rule must be able to open".into());
    why.push(
        "  - every seat that votes or gives evidence must reach a root: leave `root` unset or true"
            .into(),
    );
    why.join("\n")
}

fn init(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["template", "new-nonce", "force"])?;
    let git = Git::new(&ctx.cwd);
    let top = git.toplevel()?;
    let path = top.join(constitution::FILE);
    let nonce = || -> Result<String> {
        let mut n = [0u8; 16];
        getrandom::fill(&mut n).map_err(|e| Error::new(format!("no randomness: {e}")))?;
        Ok(hex::encode(&n))
    };
    if a.has("template") {
        if path.exists() && !a.has("force") {
            return Err(Error::new(format!(
                "{} exists; pass --force to replace it",
                path.display()
            )));
        }
        let me = keys::load(ctx, &pick(&a))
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
        if toml
            .ledger
            .as_ref()
            .and_then(|l| l.nonce.as_ref())
            .is_some()
        {
            return Err(Error::new("ratchet.toml already has a nonce"));
        }
        if toml.ledger.is_some() {
            return Err(Error::new(
                "add `nonce = \"<32 hex digits>\"` under [ledger] yourself",
            ));
        }
        std::fs::write(
            &path,
            format!("{text}\n[ledger]\nnonce = \"{}\"\n", nonce()?),
        )?;
        return ctx.say("added a [ledger] nonce to ratchet.toml");
    }
    let repo = Repo::open(ctx)?;
    let (bytes, questions) = repo.toml.genesis()?;
    let genesis = Genesis::read(&bytes).ok_or_else(|| Error::new(explain_refused(&repo.toml)))?;
    if let Some(head) = store::head(&repo.git)? {
        let state = State::load(&repo.git, &repo.toml, Some(&head))?;
        if state.genesis.id == genesis.id {
            return ctx.say(format!(
                "already a ledger here: {}",
                hex::digest(&genesis.id)
            ));
        }
        return Err(Error::new(
            "this clone holds another ledger's events; ratchet.toml no longer describes it",
        ));
    }
    let remote = repo.toml.remote();
    if repo.git.has_remote(&remote)? && store::fetch(&repo.git, &remote)?.is_some() {
        return Err(Error::new(format!(
            "{remote} already has a ledger: run `ratchet sync` to fetch it"
        )));
    }
    let mut listing = store::Listing::new();
    store::add(&repo.git, &mut listing, store::GENESIS.into(), &bytes)?;
    for (d, q) in &questions {
        store::add(&repo.git, &mut listing, store::detail_path(d), q)?;
    }
    let first = store::commit(&repo.git, &listing, &[], "ratchet: genesis")?;
    repo.git.update_ref(store::REF, &first, None)?;
    ctx.say(format!("ledger {}", hex::digest(&genesis.id)))?;
    // Import each commons' branch as it stands: a block naming no proposal, so `uncertified`. Nothing
    // decided the starting tree, and the record says so.
    let state = repo.load()?;
    let me = me(ctx, &a, &state);
    for c in state.charter.commons.clone() {
        let branch = repo.toml.branch(&c);
        let Some(commit) = repo.git.commit(&format!("refs/heads/{branch}"))? else {
            ctx.say(format!(
                "`{c}`: branch {branch} has no commits; the commons starts empty"
            ))?;
            continue;
        };
        match &me {
            Ok(me) if me.may(&state, "order", &c) => {
                let reported = report_branch(&repo, me, &c, &commit, &Target::default())?;
                ctx.say(format!("`{c}`: imported {} as {reported}", short_commit(&commit)))?;
            }
            _ => ctx.say(format!(
                "`{c}`: your key can't order it; an orderer runs `ratchet observe {branch}` to import it"
            ))?,
        }
    }
    ctx.say("Next: `ratchet sync` to publish the ledger to the remote, then each member runs `ratchet sync`.")
}

// ---- reporting blocks

/// Reports the block for a commit of a commons' branch, naming the proposal whose tree it is if one is
/// based on the head, open or not; otherwise none, so `uncertified`. Returns how it went.
fn report_branch(repo: &Repo, me: &Me, commons: &str, commit: &str, to: &Target) -> Result<String> {
    let target = manifest::of_commit(&repo.git, commit)?;
    let mut said = String::new();
    publish::publish(&repo.git, &repo.toml, me, to, |state, signer| {
        let view = state.view()?;
        let chain = state.chain(&view, commons)?;
        let head = chain
            .last()
            .ok_or_else(|| Error::new("a chain has genesis"))?;
        let change = manifest::diff(&head.manifest, &target);
        if change.is_empty() {
            said = "nothing new: the head has that tree".into();
            return Ok(Vec::new());
        }
        let head_root = head.manifest.root(Root::Full);
        let named = state
            .proposals_for_commit(&chain, commons, commit)?
            .into_iter()
            .find(|p| state.proposal(p).is_some_and(|(p, _)| p.base == head_root));
        if let Some(p) = named {
            let body = report_body(commons, head, &change, &target, commit, Some(p));
            let id = signer.sign("block", body, &[])?;
            said = format!("block {} naming {}", hex::short(&id), hex::short(&p));
            return Ok(Vec::new());
        }
        // No proposal: a block, or for a large tree several, since a body is at most 64 KiB (formats
        // §3). Only the last names the commit; the ones before it are trees no commit has.
        let chunks = chunked(&change);
        let mut below = head.clone();
        let mut ids = Vec::new();
        for (i, chunk) in chunks.iter().enumerate() {
            let manifest = below
                .manifest
                .apply(chunk)
                .ok_or_else(|| Error::new("a change doesn't apply"))?;
            let last = i + 1 == chunks.len();
            let outside = last.then_some(commit);
            let body = report_body_at(commons, &below, chunk, &manifest, outside, None);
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
                commit: outside.map(str::to_string),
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

fn report_body(
    commons: &str,
    head: &BlockInfo,
    change: &[kernel::event::Change],
    target: &kernel::Manifest,
    commit: &str,
    proposal: Option<Digest>,
) -> Value {
    report_body_at(commons, head, change, target, Some(commit), proposal)
}

fn report_body_at(
    commons: &str,
    head: &BlockInfo,
    change: &[kernel::event::Change],
    target: &kernel::Manifest,
    outside: Option<&str>,
    proposal: Option<Digest>,
) -> Value {
    fields([
        (0, Value::Bytes(commons.as_bytes().to_vec())),
        (
            1,
            Value::Int(i64::try_from(head.height + 1).unwrap_or(i64::MAX)),
        ),
        (2, head.id.value()),
        (3, state::rows(change)),
        (4, target.root(Root::Full).value()),
        (
            5,
            outside.map_or(Value::Null, |c| Value::Bytes(c.as_bytes().to_vec())),
        ),
        (6, proposal.map_or(Value::Null, |p| p.value())),
    ])
}

// ---- propose

/// Issue keys like `ENG-123` for the given team prefixes, in any case, uppercased.
pub(crate) fn issue_keys(text: &str, teams: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let upper = text.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    for team in teams {
        let pat = format!("{}-", team.to_ascii_uppercase());
        let mut from = 0;
        while let Some(at) = upper.get(from..).and_then(|s| s.find(&pat)) {
            let start = from + at;
            let digits_at = start + pat.len();
            let digits: String = upper
                .get(digits_at..)
                .unwrap_or_default()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            let before_ok =
                start == 0 || !bytes.get(start - 1).is_some_and(u8::is_ascii_alphanumeric);
            let after_ok = !bytes
                .get(digits_at + digits.len())
                .is_some_and(u8::is_ascii_alphanumeric);
            if !digits.is_empty() && before_ok && after_ok {
                let key = format!("{}-{digits}", team.to_ascii_uppercase());
                if !out.contains(&key) {
                    out.push(key);
                }
            }
            from = digits_at;
        }
    }
    out
}

fn link_body(p: &Digest, commit: &str, branch: Option<&str>, issues: &[String]) -> Value {
    let mut parts = vec![(0, p.value()), (1, Value::Text(commit.into()))];
    if let Some(b) = branch {
        parts.push((2, Value::Text(b.into())));
    }
    if !issues.is_empty() {
        parts.push((
            3,
            Value::Array(issues.iter().map(|k| Value::Text(k.clone())).collect()),
        ));
    }
    fields(parts)
}

fn propose(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["title", "if-missing", "push"])?;
    let repo = Repo::open(ctx)?;
    repo.pull_for(&a)?;
    let commons = commons_of(&a, &repo.toml);
    let rev = a.take().unwrap_or_else(|| "HEAD".into());
    let commit = repo
        .git
        .commit(&rev)?
        .ok_or_else(|| Error::new(format!("`{rev}` isn't a commit here")))?;
    let state = repo.load()?;
    let me = me(ctx, &a, &state)?;
    let branch = if rev == "HEAD" {
        repo.git.current_branch()?
    } else if repo.git.commit(&format!("refs/heads/{rev}"))?.is_some() {
        Some(rev.clone())
    } else {
        None
    };
    let tree = manifest::of_commit(&repo.git, &commit)?;
    let mut text = branch.clone().unwrap_or_default();
    let mut said = String::new();
    {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let head = chain
            .last()
            .ok_or_else(|| Error::new("a chain has genesis"))?;
        if let Some(hc) = &head.commit
            && repo.git.has_object(hc)?
            && !repo.git.is_ancestor(hc, &commit)?
        {
            return Err(Error::new(format!(
                "{} doesn't descend from {}, the head of `{commons}`: rebase onto it, then propose",
                short_commit(&commit),
                short_commit(hc)
            )));
        }
        if let Some(hc) = &head.commit {
            text.push('\n');
            text.push_str(
                &repo
                    .git
                    .run(&["log", "--format=%B", &format!("{hc}..{commit}")])
                    .unwrap_or_default(),
            );
        }
    }
    if let Some(t) = a.opt("title") {
        text.push('\n');
        text.push_str(t);
    }
    let issues = issue_keys(&text, &repo.toml.linear.teams);
    if !me.may(&state, "propose", &commons) {
        if a.has("if-missing") {
            let view = state.view()?;
            let chain = state.chain(&view, &commons)?;
            let found = state.proposals_for_commit(&chain, &commons, &commit)?;
            return ctx.say(match found.first() {
                Some(p) => format!("proposal {} proposes {}", hex::short(p), short_commit(&commit)),
                None => format!(
                    "no proposal for {} yet, and `{}` may not propose: its author runs `ratchet propose` and `ratchet sync`",
                    short_commit(&commit),
                    me.seat
                ),
            });
        }
        return Err(Error::new(format!(
            "`{}` may not propose on `{commons}`",
            me.seat
        )));
    }
    let branch_name = branch.clone();
    publish::publish(&repo.git, &repo.toml, &me, &target(&a), |state, signer| {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let head = chain
            .last()
            .ok_or_else(|| Error::new("a chain has genesis"))?;
        let head_root = head.manifest.root(Root::Full);
        let change = manifest::diff(&head.manifest, &tree);
        if change.is_empty() {
            return Err(Error::new(format!(
                "{} has the tree `{commons}` already has: nothing to propose",
                short_commit(&commit)
            )));
        }
        let existing = state
            .proposals_for_commit(&chain, &commons, &commit)?
            .into_iter()
            .find(|p| state.proposal(p).is_some_and(|(p, _)| p.base == head_root));
        if let Some(p) = existing {
            let linked = state.domain(GIT_COMMIT).into_iter().any(|(_, f)| {
                matches!(f.get(&0), Some(Value::Bytes(b)) if b.as_slice() == p.as_bytes())
                    && matches!(f.get(&1), Some(Value::Text(c)) if *c == commit)
            });
            said = format!(
                "proposal {} already proposes {}",
                hex::short(&p),
                short_commit(&commit)
            );
            if !linked {
                signer.sign(
                    GIT_COMMIT,
                    link_body(&p, &commit, branch_name.as_deref(), &issues),
                    &[p],
                )?;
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
        signer.sign(
            GIT_COMMIT,
            link_body(&p, &commit, branch_name.as_deref(), &issues),
            &[p],
        )?;
        said = format!(
            "proposed {} on `{commons}`: {} file(s) from {}{}",
            hex::short(&p),
            change.len(),
            short_commit(&commit),
            if issues.is_empty() {
                String::new()
            } else {
                format!(", linking {}", issues.join(", "))
            }
        );
        Ok(Vec::new())
    })?;
    ctx.say(said)
}

// ---- rulings

const REASON: &str = "application/vnd.ratchet.reason.v1+text";

fn reason(a: &Args) -> (Digest, Vec<u8>) {
    let text = a
        .opt("m")
        .or(a.opt("message"))
        .unwrap_or("")
        .as_bytes()
        .to_vec();
    (Digest::of(REASON, &text), text)
}

fn resolve_here(
    ctx: &Ctx,
    a: &mut Args,
    repo: &Repo,
    what: &str,
) -> Result<(State, Digest, String)> {
    repo.pull_for(a)?;
    let commons = commons_of(a, &repo.toml);
    let given = a.take().ok_or_else(|| {
        Error::new(format!(
            "{what} which proposal? Give its id, commit or branch"
        ))
    })?;
    let _ = ctx;
    let state = repo.load()?;
    let view = state.view()?;
    let chain = state.chain(&view, &commons)?;
    let id = state.resolve(&chain, &commons, &given)?;
    drop(chain);
    drop(view);
    Ok((state, id, commons))
}

fn rule(ctx: &mut Ctx, mut a: Args, action: &str) -> Result<()> {
    a.only(&["m", "message", "push"])?;
    let repo = Repo::open(ctx)?;
    let (state, p, commons) = resolve_here(ctx, &mut a, &repo, action)?;
    let me = me(ctx, &a, &state)?;
    if !me.may(&state, &format!("rule/{action}"), &commons) {
        return Err(Error::new(format!(
            "`{}` may not {action} on `{commons}`",
            me.seat
        )));
    }
    let author = state.proposal(&p).map(|(_, g)| state.who(&g));
    let (rd, rt) = reason(&a);
    let ids = publish::publish(&repo.git, &repo.toml, &me, &target(&a), |_, signer| {
        let body = fields([
            (0, Value::Bytes(action.as_bytes().to_vec())),
            (1, Value::Array(vec![Value::Int(0), p.value()])),
            (2, rd.value()),
        ]);
        signer.sign("ruling", body, &[p])?;
        Ok(vec![(rd, rt.clone())])
    })?;
    ctx.say(format!(
        "{action} {} on {} by {}",
        ids.first().map(hex::short).unwrap_or_default(),
        hex::short(&p),
        me.seat
    ))?;
    if author.as_deref() == Some(me.seat.as_str()) && action == "approve" {
        ctx.say("note: you are its author; where the rule sets the author apart, your approval doesn't count")?;
    }
    Ok(())
}

fn obligation_id(state: &State, name: &str) -> Result<Digest> {
    if let Some(o) = state.charter.obligation(name) {
        return Ok(o.id);
    }
    state
        .charter
        .obligations
        .iter()
        .find(|(_, o)| hex::hash_part(&o.id).starts_with(&name.to_ascii_lowercase()))
        .map(|(_, o)| o.id)
        .ok_or_else(|| Error::new(format!("no obligation `{name}` in the charter")))
}

fn waive(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["obligation", "m", "message", "push"])?;
    let repo = Repo::open(ctx)?;
    let (state, p, commons) = resolve_here(ctx, &mut a, &repo, "waive")?;
    let me = me(ctx, &a, &state)?;
    let ob = obligation_id(
        &state,
        a.opt("obligation")
            .ok_or_else(|| Error::new("--obligation"))?,
    )?;
    if !me.may(&state, "rule/waive", &commons) {
        return Err(Error::new(format!(
            "`{}` may not waive on `{commons}`",
            me.seat
        )));
    }
    let (rd, rt) = reason(&a);
    publish::publish(&repo.git, &repo.toml, &me, &target(&a), |_, signer| {
        let body = fields([
            (0, Value::Bytes(b"waive".to_vec())),
            (1, Value::Array(vec![Value::Int(2), p.value(), ob.value()])),
            (2, rd.value()),
        ]);
        signer.sign("ruling", body, &[p])?;
        Ok(vec![(rd, rt.clone())])
    })?;
    ctx.say(format!(
        "waived {} for {}; the waiver is marked on every state it changes",
        hex::short(&ob),
        hex::short(&p)
    ))
}

fn set_aside(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["m", "message", "push"])?;
    let repo = Repo::open(ctx)?;
    let commons = commons_of(&a, &repo.toml);
    let given = a
        .take()
        .ok_or_else(|| Error::new("set aside which event? Give its id"))?;
    let state = repo.load()?;
    let me = me(ctx, &a, &state)?;
    let lower = given.to_ascii_lowercase();
    let found: Vec<Digest> = state
        .events
        .iter()
        .map(|l| l.id)
        .filter(|id| hex::hash_part(id).starts_with(&lower))
        .collect();
    let [t] = found.as_slice() else {
        return Err(Error::new(format!(
            "`{given}` names {} events",
            found.len()
        )));
    };
    let t = *t;
    if !me.may(&state, "rule/set-aside", &commons) {
        return Err(Error::new(format!(
            "`{}` may not set aside on `{commons}`",
            me.seat
        )));
    }
    let (rd, rt) = reason(&a);
    publish::publish(&repo.git, &repo.toml, &me, &target(&a), |_, signer| {
        let body = fields([
            (0, Value::Bytes(b"set-aside".to_vec())),
            (1, Value::Array(vec![Value::Int(3), t.value()])),
            (2, rd.value()),
        ]);
        signer.sign("ruling", body, &[t])?;
        Ok(vec![(rd, rt.clone())])
    })?;
    ctx.say(format!(
        "set aside {}; it stays in the record, marked",
        hex::short(&t)
    ))
}

// ---- evidence

const DETAIL: &str = "application/vnd.ratchet.detail.v1+json";

fn evidence(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&[
        "obligation",
        "proposal",
        "result",
        "kind",
        "note",
        "push",
        "if-missing",
        "guard-workflow",
        "run-path",
        "pr-head",
        "base",
    ])?;
    let sub = a
        .take()
        .ok_or_else(|| Error::new("evidence run or evidence record"))?;
    let repo = Repo::open(ctx)?;
    repo.pull_for(&a)?;
    let commons = commons_of(&a, &repo.toml);
    let state = repo.load()?;
    let me = me(ctx, &a, &state)?;
    let ob_name = a
        .opt("obligation")
        .ok_or_else(|| Error::new("--obligation <name>"))?
        .to_string();
    let ob_id = obligation_id(&state, &ob_name)?;
    let ob = state
        .charter
        .obligations
        .iter()
        .find(|(_, o)| o.id == ob_id)
        .map(|(_, o)| o.clone())
        .ok_or_else(|| Error::new("no such obligation"))?;
    let kind = match a.opt("kind") {
        Some(k) => k.to_string(),
        None => ob
            .kinds
            .iter()
            .map(|k| String::from_utf8_lossy(k).into_owned())
            .find(|k| me.may(&state, &format!("evidence/{k}"), &commons))
            .ok_or_else(|| {
                Error::new(format!(
                    "`{}` may give none of the evidence kinds `{ob_name}` takes",
                    me.seat
                ))
            })?,
    };
    let given = a
        .opt("proposal")
        .map(str::to_string)
        .or_else(|| a.take())
        .unwrap_or_else(|| "HEAD".into());
    let (p, commit) = {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let (p, named) = state.resolve_rev(&chain, &commons, &given)?;
        let commit = match named {
            Some(c) => Some(c),
            None => state
                .commits_of(&chain, &p)
                .into_iter()
                .find(|(_, ok)| *ok)
                .map(|(c, _)| c),
        };
        (p, commit)
    };
    if a.has("if-missing")
        && state.evidence_on(&p).iter().any(|(l, e)| {
            l.event.under == me.grant
                && e.obligation == ob_id
                && e.outcome != kernel::Outcome::Unable
        })
    {
        return ctx.say(format!(
            "`{}` already gave evidence on {} toward `{ob_name}`",
            me.seat,
            hex::short(&p)
        ));
    }
    let (result, detail) = match sub.as_str() {
        "run" => {
            if a.rest.is_empty() {
                return Err(Error::new("evidence run --obligation O -- <command...>"));
            }
            let commit = commit.ok_or_else(|| {
                Error::new(
                    "this clone has no commit for that proposal: fetch it, or name the commit",
                )
            })?;
            let (result, detail) = run_in_worktree(&repo.git, &commit, &a.rest)?;
            (result, detail)
        }
        "record" => {
            let result = match a.opt("result") {
                Some("pass") => 0,
                Some("fail") => 1,
                Some("unable") => 2,
                _ => return Err(Error::new("--result pass, fail or unable")),
            };
            let guard = match a.opt("guard-workflow") {
                Some(path) => {
                    let c = commit.as_deref().ok_or_else(|| {
                        Error::new("--guard-workflow needs the proposal's commit in this clone")
                    })?;
                    // Which run this is, from the workflow_run payload: a pull request can add a workflow of
                    // the same name at another path, or one run for another commit. Then nothing is signed.
                    if let Some(run) = a.opt("run-path")
                        && run != path
                    {
                        return Err(Error::new(format!(
                            "the run came from {run}, not {path}: it isn't the test workflow, and nothing was signed"
                        )));
                    }
                    if let Some(head) = a.opt("pr-head")
                        && head != c
                    {
                        return Err(Error::new(format!(
                            "the run is for {c}, but the pull request's head is {head}: nothing was signed"
                        )));
                    }
                    guard(&repo, &commons, &ob_name, c, path, a.opt("base"))?
                }
                None => None,
            };
            let (result, detail) = match &guard {
                Some(reason) => (
                    2,
                    serde_json::json!({
                        "recorded": "unable",
                        "commit": commit,
                        "guard": reason,
                        "note": a.opt("note"),
                    }),
                ),
                None => (
                    result,
                    serde_json::json!({
                        "recorded": a.opt("result"),
                        "commit": commit,
                        "note": a.opt("note"),
                    }),
                ),
            };
            if let Some(reason) = &guard {
                ctx.say(format!("guard: {reason}"))?;
            }
            (result, detail)
        }
        other => return Err(Error::new(format!("no `evidence {other}`: run or record"))),
    };
    let detail_bytes = serde_json::to_vec(&detail).map_err(|e| Error::new(e.to_string()))?;
    let dd = Digest::of(DETAIL, &detail_bytes);
    let words = ["pass", "fail", "unable"];
    let ids = publish::publish(&repo.git, &repo.toml, &me, &target(&a), |state, signer| {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let (proposal, _) = state
            .proposal(&p)
            .ok_or_else(|| Error::new("the proposal is gone"))?;
        let (base, proposed) = state.proposed(&chain, proposal).ok_or_else(|| {
            Error::new("the proposal's base isn't on the chain: no version can be made")
        })?;
        // The conservative slice: everything the proposed version holds, in full (formats §8). Without
        // a `narrow/<kind>` grant the kernel judges it by everything anyway.
        let slice = Value::Array(vec![
            Value::Null,
            Value::Bytes(Vec::new()),
            Value::Null,
            Value::Int(0),
            proposed.root(Root::Full).value(),
        ]);
        let body = fields([
            (0, ob_id.value()),
            (1, Value::Int(result)),
            (2, Value::Bytes(kind.as_bytes().to_vec())),
            (3, fields([(0, p.value()), (1, base.event.value())])),
            (4, Value::Array(vec![slice])),
            (6, dd.value()),
        ]);
        signer.sign("evidence", body, &[p])?;
        Ok(vec![(dd, detail_bytes.clone())])
    })?;
    ctx.say(format!(
        "{} evidence {} toward `{ob_name}` on {} by {}",
        words
            .get(usize::try_from(result).unwrap_or(2))
            .unwrap_or(&"?"),
        ids.first().map(hex::short).unwrap_or_default(),
        hex::short(&p),
        me.seat
    ))
}

/// The guard CI passes before it signs a result for a pull request's commit. `on: pull_request` runs the
/// workflow as the pull request has it, so the result is CI's only if the pull request changed neither
/// the test workflow nor `ratchet.toml`, byte for byte against the base branch, and the base's workflow
/// runs the command the base's `ratchet.toml` gives the obligation. Returns why not, if not: then CI signs
/// `unable`, and a member must run the evidence.
pub(crate) fn guard(
    repo: &Repo,
    commons: &str,
    obligation: &str,
    commit: &str,
    workflow: &str,
    base: Option<&str>,
) -> Result<Option<String>> {
    let branch = repo.toml.branch(commons);
    let base = match base {
        Some(b) => b.to_string(),
        None => {
            let tracking = format!("refs/remotes/{}/{branch}", repo.toml.remote());
            if repo.git.commit(&tracking)?.is_some() {
                tracking
            } else {
                format!("refs/heads/{branch}")
            }
        }
    };
    let base_commit = repo
        .git
        .commit(&base)?
        .ok_or_else(|| Error::new(format!("no base `{base}` to compare with")))?;
    let member = format!(
        "a member must run the evidence (`ratchet evidence run --obligation {obligation} -- ...`)"
    );
    for path in [workflow, constitution::FILE] {
        let at_base = repo.git.blob_at(&base_commit, path)?;
        if at_base.is_none() {
            return Ok(Some(format!(
                "{branch} has no {path}, so CI's result can't be checked: {member}"
            )));
        }
        if repo.git.blob_at(commit, path)? != at_base {
            return Ok(Some(format!(
                "the pull request changes {path}, so CI's result can't be trusted: {member}"
            )));
        }
    }
    let toml = Toml::parse(
        &repo
            .git
            .run(&["show", &format!("{base_commit}:{}", constitution::FILE)])?,
    )?;
    let Some(command) = toml
        .obligation
        .get(obligation)
        .and_then(|o| o.command.as_ref())
        .map(constitution::Command::argv)
    else {
        return Ok(Some(format!(
            "`{obligation}` has no command in ratchet.toml on {branch}: {member}"
        )));
    };
    let want = format!("run: {}", crate::workflow::command_line(&command));
    let yml = repo
        .git
        .run(&["show", &format!("{base_commit}:{workflow}")])?;
    if !yml.lines().any(|l| l.trim() == want) {
        return Ok(Some(format!(
            "{workflow} on {branch} doesn't run `{}`, the command ratchet.toml gives `{obligation}`; \
             regenerate it with `ratchet github init-workflow --force`. Until then {member}",
            command.join(" ")
        )));
    }
    Ok(None)
}

/// Runs a command in a temporary worktree of a commit, with the console's stdio. Pass if it exits 0.
fn run_in_worktree(git: &Git, commit: &str, argv: &[String]) -> Result<(i64, serde_json::Value)> {
    let mut tag = [0u8; 6];
    getrandom::fill(&mut tag).map_err(|e| Error::new(e.to_string()))?;
    let dir = std::env::temp_dir().join(format!("ratchet-evidence-{}", hex::encode(&tag)));
    let dir_s = dir.to_string_lossy().into_owned();
    git.run(&["worktree", "add", "--detach", "--quiet", &dir_s, commit])?;
    let started = std::time::Instant::now();
    let (program, args) = argv.split_first().ok_or_else(|| Error::new("no command"))?;
    let status = std::process::Command::new(program)
        .args(args)
        .current_dir(&dir)
        .status();
    let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let _ = git.run(&["worktree", "remove", "--force", &dir_s]);
    let _ = std::fs::remove_dir_all(&dir);
    let (result, exit) = match status {
        Ok(s) if s.success() => (0, s.code()),
        Ok(s) => (1, s.code()),
        Err(_) => (2, None),
    };
    let detail = serde_json::json!({ "command": argv, "commit": commit, "exit": exit, "ms": ms });
    Ok((result, detail))
}

// ---- status, log

fn genesis_warning(repo: &Repo, state: &State) -> Option<String> {
    let branch = repo.toml.branch(&repo.toml.default_commons());
    let text = repo
        .git
        .run(&[
            "show",
            &format!("refs/heads/{branch}:{}", constitution::FILE),
        ])
        .ok()?;
    let toml = Toml::parse(&text).ok()?;
    let (bytes, _) = toml.genesis().ok()?;
    (bytes.as_slice() != state.genesis.bytes()).then(|| {
        format!(
            "warning: ratchet.toml on {branch} doesn't describe this ledger's genesis; it may have been edited \
             after `init`, or this is another team's ledger"
        )
    })
}

fn status(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["all"])?;
    let repo = Repo::open(ctx)?;
    let commons = commons_of(&a, &repo.toml);
    let state = repo.load()?;
    if let Some(w) = genesis_warning(&repo, &state) {
        ctx.say(w)?;
    }
    if !state.unadmitted.is_empty() {
        ctx.say(format!(
            "note: {} stored item(s) aren't events here (`ratchet log --all` lists them)",
            state.unadmitted.len()
        ))?;
    }
    let here = Here {
        state,
        commons: commons.clone(),
    };
    let chain = here.chain()?;
    if let Some(given) = a.take() {
        let id = here.state.resolve(&chain, &commons, &given)?;
        return ctx.say(here.summary(&id)?.text());
    }
    let head = chain
        .last()
        .ok_or_else(|| Error::new("a chain has genesis"))?;
    ctx.say(format!(
        "`{commons}` at height {} ({})",
        head.height,
        head.commit
            .as_deref()
            .map_or_else(|| "genesis".to_string(), |c| short_commit(c).to_string())
    ))?;
    let mut lines = Vec::new();
    for (id, _, _) in here.state.proposals(&commons) {
        let s = here.summary(&id)?;
        if s.landed.is_some() && !a.has("all") {
            continue;
        }
        if !s.based && !a.has("all") {
            continue;
        }
        lines.push(format!(
            "{}  {:<6}  {:<8}  {}  {}",
            hex::short(&id),
            s.word(),
            s.author,
            s.commit.as_deref().map_or("?", short_commit),
            s.missing.first().cloned().unwrap_or_default()
        ));
    }
    if lines.is_empty() {
        lines.push("no open proposals".into());
    }
    for l in lines {
        ctx.say(l)?;
    }
    Ok(())
}

fn log(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["all"])?;
    let repo = Repo::open(ctx)?;
    let commons = commons_of(&a, &repo.toml);
    let state = repo.load()?;
    let view = state.view()?;
    let chain = state.chain(&view, &commons)?;
    ctx.say(format!("ledger {}", hex::digest(&state.lid())))?;
    for b in chain.iter().rev() {
        if b.height == 0 {
            ctx.say("#0  genesis")?;
            continue;
        }
        let proposal = b.report.as_ref().and_then(|r| r.proposal);
        ctx.say(format!(
            "#{}  block {}  {}  {:<11}  {}",
            b.height,
            hex::short(&b.id),
            b.commit.as_deref().map_or("?", short_commit),
            view.status(&b.id),
            proposal.map_or_else(
                || "no proposal".to_string(),
                |p| format!("proposal {}", hex::short(&p))
            )
        ))?;
    }
    ctx.say(format!("{} events", state.events.len()))?;
    if a.has("all") {
        for line in state.charter.describe() {
            ctx.say(format!("  {line}"))?;
        }
        for l in &state.events {
            ctx.say(format!(
                "  {} {:<12} seq {:<3} by {}",
                hex::short(&l.id),
                l.event.kind,
                l.event.seq,
                state.who(&l.event.under)
            ))?;
        }
        for (path, why) in &state.unadmitted {
            ctx.say(format!("  not here: {path}: {why}"))?;
        }
    }
    Ok(())
}

// ---- land, observe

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

/// Makes a checkpoint: pins every commons' head, so the statuses below are final (proofs §4). Only
/// published: two checkpoints made apart would fork the charter (blocks §8).
fn checkpoint(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&["push"])?;
    let repo = Repo::open(ctx)?;
    let state = repo.load()?;
    let me = me(ctx, &a, &state)?;
    if !me.may(&state, "order", "charter") {
        return Err(Error::new(format!(
            "`{}` may not order the charter",
            me.seat
        )));
    }
    let to = Target {
        remote: Some(
            a.opt("push")
                .map_or_else(|| repo.toml.remote(), str::to_string),
        ),
        branch: None,
    };
    let ids = publish::publish(&repo.git, &repo.toml, &me, &to, |state, signer| {
        let view = state.view()?;
        signer.sign("charter", checkpoint_body(state, &view, &[])?, &[])?;
        Ok(Vec::new())
    })?;
    ctx.say(format!(
        "checkpoint {}: every block below it is final",
        ids.first().map(hex::short).unwrap_or_default()
    ))
}

fn land(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["local", "push", "no-move", "checkpoint"])?;
    let repo = Repo::open(ctx)?;
    if !a.has("local") {
        let remote = a
            .opt("push")
            .map_or_else(|| repo.toml.remote(), str::to_string);
        publish::pull(&repo.git, &remote)?;
    }
    let (state, p, commons) = resolve_here(ctx, &mut a, &repo, "land")?;
    let me = me(ctx, &a, &state)?;
    if !me.may(&state, "order", &commons) {
        return Err(Error::new(format!(
            "`{}` may not order `{commons}`",
            me.seat
        )));
    }
    let checkpoint = a.has("checkpoint");
    if checkpoint && (a.has("local") || !me.may(&state, "order", "charter")) {
        return Err(Error::new(
            "--checkpoint needs `order charter`, and a push: a checkpoint made apart could fork the charter",
        ));
    }
    let branch = repo.toml.branch(&commons);
    let commit = {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        if state.landing(&view, &chain, &p).is_some() {
            return Err(Error::new(format!("{} has landed already", hex::short(&p))));
        }
        state
            .commits_of(&chain, &p)
            .into_iter()
            .find(|(_, ok)| *ok)
            .map(|(c, _)| c)
            .ok_or_else(|| {
                Error::new("this clone has no commit for that proposal: fetch its branch first")
            })?
    };
    let remote = if a.has("local") {
        None
    } else {
        Some(
            a.opt("push")
                .map_or_else(|| repo.toml.remote(), str::to_string),
        )
    };
    if let Some(r) = &remote {
        // Fetch the branch as the remote has it, to fast-forward from there.
        let _ = repo.git.run(&["fetch", "--no-tags", "--quiet", r, &branch]);
    }
    let to = Target {
        remote: remote.clone(),
        branch: remote.as_ref().map(|_| (branch.clone(), commit.clone())),
    };
    let mut said = String::new();
    publish::publish(&repo.git, &repo.toml, &me, &to, |state, signer| {
        let view = state.view()?;
        let chain = state.chain(&view, &commons)?;
        let head = chain
            .last()
            .ok_or_else(|| Error::new("a chain has genesis"))?;
        let (proposal, _) = state
            .proposal(&p)
            .ok_or_else(|| Error::new("the proposal is gone"))?;
        if proposal.base != head.manifest.root(Root::Full) {
            return Err(Error::new(format!(
                "`{commons}` has moved since {} was proposed: rebase, propose again, and land that",
                hex::short(&p)
            )));
        }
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
        let body = report_body(&commons, head, &proposal.change, &target, &commit, Some(p));
        let id = signer.sign("block", body, &[p])?;
        said = format!(
            "landed {} as block {} at height {height}",
            hex::short(&p),
            hex::short(&id)
        );
        if checkpoint {
            let block = kernel::Report {
                commons: commons.as_bytes().to_vec(),
                height: u64::try_from(height).unwrap_or(u64::MAX),
                prev: head.id,
                change: Vec::new(),
                root: target.root(Root::Full),
                outside: Some(commit.as_bytes().to_vec()),
                proposal: None,
            }
            .id();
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
    ctx.say(said)?;
    if a.has("no-move") {
        return Ok(());
    }
    move_branch(&repo.git, &branch, &commit)?;
    ctx.say(format!(
        "{branch} is at {}{}",
        short_commit(&commit),
        remote
            .map(|r| format!(", here and on {r}"))
            .unwrap_or_default()
    ))
}

/// Fast-forwards a local branch to a commit: by merge if it is checked out and clean, else by ref.
fn move_branch(git: &Git, branch: &str, commit: &str) -> Result<()> {
    let full = format!("refs/heads/{branch}");
    let old = git.commit(&full)?;
    if let Some(old) = &old {
        if old == commit {
            return Ok(());
        }
        if !git.is_ancestor(old, commit)? {
            return Err(Error::new(format!(
                "local {branch} has commits the landing doesn't; it wasn't moved"
            )));
        }
    }
    if git.current_branch()?.as_deref() == Some(branch) {
        git.run(&["merge", "--ff-only", "--quiet", commit])
            .map(|_| ())
    } else {
        git.update_ref(&full, commit, old.as_deref())
    }
}

fn observe(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["push", "local"])?;
    let repo = Repo::open(ctx)?;
    let commons = commons_of(&a, &repo.toml);
    let branch = repo.toml.branch(&commons);
    repo.pull_for(&a)?;
    let rev = a.take().unwrap_or_else(|| format!("refs/heads/{branch}"));
    let commit = repo
        .git
        .commit(&rev)?
        .ok_or_else(|| Error::new(format!("`{rev}` isn't a commit here")))?;
    let state = repo.load()?;
    let me = me(ctx, &a, &state)?;
    if !me.may(&state, "order", &commons) {
        return Err(Error::new(format!(
            "`{}` may not order `{commons}`",
            me.seat
        )));
    }
    let said = report_branch(&repo, &me, &commons, &commit, &target(&a))?;
    ctx.say(said)
}

// ---- proofs

fn prove(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["out"])?;
    let repo = Repo::open(ctx)?;
    let (state, p, commons) = resolve_here(ctx, &mut a, &repo, "prove")?;
    let view = state.view()?;
    let chain = state.chain(&view, &commons)?;
    // A landed decision is proved from its landing; one that stands, from everything known here.
    let anchors: Vec<Digest> = match state.landing(&view, &chain, &p) {
        // From the first charter block that pins it, if one does: then the landing is final (proofs §4).
        Some(b) => {
            let pin = state.events.iter().find(|l| match &l.event.body {
                kernel::Body::Charter(cb) => {
                    cb.pins.values().any(|pinned| *pinned == b.id) && view.level(&l.id).is_some()
                }
                _ => false,
            });
            vec![pin.map_or(b.event, |l| l.id)]
        }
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
    let out = match a.opt("out") {
        Some(o) => ctx.cwd.join(o),
        None => ctx.cwd.join(format!("ratchet-{}.proof", hex::short(&p))),
    };
    std::fs::write(&out, &bytes)?;
    let mut checker = Checker::new(state.lid(), None, None, None);
    let outcome = checker.check(&bytes);
    ctx.say(format!("wrote {} ({} bytes)", out.display(), bytes.len()))?;
    ctx.say(describe_outcome(&outcome))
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

pub(crate) fn describe_outcome(outcome: &Checked) -> String {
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
    let path = ctx.cwd.join(&file);
    let bytes = std::fs::read(&path)?;
    let ledger = match a.opt("ledger") {
        Some(l) => {
            hex::parse_digest(l).ok_or_else(|| Error::new("--ledger takes a ledger id in hex"))?
        }
        None => match Repo::open(ctx).and_then(|r| r.load()) {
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
    let git = Git::new(&ctx.cwd);
    let top = git.toplevel()?;
    let git = Git::new(&top);
    let toml = std::fs::read_to_string(top.join(constitution::FILE))
        .ok()
        .and_then(|t| Toml::parse(&t).ok())
        .unwrap_or_default();
    let remote = a.take().unwrap_or_else(|| toml.remote());
    let before = match store::head(&git)? {
        Some(h) => store::listing(&git, &h)?.len(),
        None => 0,
    };
    let head = if a.has("pull-only") {
        publish::pull(&git, &remote)?
    } else {
        publish::sync(&git, &remote)?
    };
    let after = match &head {
        Some(h) => store::listing(&git, h)?.len(),
        None => 0,
    };
    match head {
        None => ctx.say(format!("neither this clone nor {remote} has a ledger yet")),
        Some(_) => ctx.say(format!(
            "synced with {remote}: {after} stored item(s), {} new here",
            after.saturating_sub(before)
        )),
    }
}

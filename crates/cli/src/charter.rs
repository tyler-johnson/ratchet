//! `ratchet charter`: what `ratchet.toml` would change in the charter in force, proposed for the charter's
//! own rule to decide, and carried out as a charter block once that rule opens it. So a seat is admitted,
//! a key replaced, a seat removed or a rule changed by editing the file and proposing the difference.

use crate::Ctx;
use crate::args::Args;
use crate::commands::charter_body;
use crate::core::Core;
use client::constitution::{Kept, fields};
use client::publish::Target;
use client::state::{self, State};
use client::{Error, Result, hex};
use kernel::cbor::{self, Value};
use kernel::event::Change;
use kernel::id::ENTRY;
use kernel::{Body, Digest, Root};
use std::collections::{BTreeMap, BTreeSet};

/// The names `ratchet.toml` writes. Other entries in the charter, as `ended/` or `kernel`, it leaves be.
const WRITTEN: &[&str] = &["seat/", "root/", "commons/", "rule/", "oblige/"];

pub(crate) fn run(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    let sub = a.take().unwrap_or_else(|| "diff".into());
    match sub.as_str() {
        "diff" => diff(ctx, a),
        "propose" => propose(ctx, a),
        "status" => status(ctx, a),
        "land" => land(ctx, a),
        other => Err(Error::new(format!(
            "no `charter {other}`: diff, propose, status or land"
        ))),
    }
}

/// What `ratchet.toml` changes in the charter in force: the change, names rising, the content of each
/// entry it sets, in order, and the questions its obligations ask.
pub(crate) fn wanted(core: &Core, state: &State) -> Result<(Vec<Change>, Vec<Vec<u8>>, Kept)> {
    let (entries, questions) = core.toml.entries()?;
    let mut to: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
    for (name, value) in entries {
        to.insert(name.into_bytes(), cbor::encode(&value));
    }
    let now: BTreeMap<Vec<u8>, Digest> = state.charter.manifest.entries().into_iter().collect();
    let mut names: BTreeSet<Vec<u8>> = to.keys().cloned().collect();
    names.extend(
        now.keys()
            .filter(|n| WRITTEN.iter().any(|w| n.starts_with(w.as_bytes())))
            .cloned(),
    );
    let mut change = Vec::new();
    let mut contents = Vec::new();
    for name in names {
        let from = now.get(&name).copied();
        let content = to.get(&name);
        let digest = content.map(|c| Digest::of(ENTRY, c));
        if from != digest {
            if let Some(c) = content {
                contents.push(c.clone());
            }
            change.push((name, from, digest));
        }
    }
    Ok((change, contents, questions))
}

/// A change's lines: `+` an entry added, `~` one changed, `-` one removed.
fn lines(change: &[Change]) -> Vec<String> {
    change
        .iter()
        .map(|(name, from, to)| {
            let mark = match (from, to) {
                (None, _) => '+',
                (_, None) => '-',
                _ => '~',
            };
            format!("  {mark} {}", String::from_utf8_lossy(name))
        })
        .collect()
}

fn diff(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&[])?;
    let mut core = Core::open(ctx, &a)?;
    let state = core.load()?;
    let (change, _, _) = wanted(&core, &state)?;
    if change.is_empty() {
        return core.say("ratchet.toml says what the charter in force says");
    }
    core.say(format!(
        "ratchet.toml changes {} entr{} of the charter in force; `ratchet charter propose` proposes it:",
        change.len(),
        if change.len() == 1 { "y" } else { "ies" }
    ))?;
    for l in lines(&change) {
        core.say(l)?;
    }
    Ok(())
}

/// The charter block that carried a proposal out, on the line.
fn landed(state: &State, view: &kernel::View, p: &Digest) -> Option<Digest> {
    view.charter().into_iter().find(|b| {
        state
            .event(b)
            .is_some_and(|l| matches!(&l.event.body, Body::Charter(cb) if cb.proposal == Some(*p)))
    })
}

fn propose(ctx: &mut Ctx, a: Args) -> Result<()> {
    a.only(&[])?;
    let mut core = Core::open(ctx, &a)?;
    core.pull_for_push()?;
    let state = core.load()?;
    let me = core.me(&state)?;
    let (change, contents, questions) = wanted(&core, &state)?;
    if change.is_empty() {
        return core.say("ratchet.toml says what the charter in force says: nothing to propose");
    }
    let names: Vec<Vec<u8>> = change.iter().map(|(n, _, _)| n.clone()).collect();
    if !me.may_all("propose", "charter", &names) {
        return Err(Error::new(format!(
            "`{}` may not propose this on the charter: its grant lacks `propose charter` on some of it",
            me.label(&state)
        )));
    }
    let view = state.view()?;
    let same = state
        .proposals("charter")
        .into_iter()
        .find(|(id, p, _)| p.change == change && landed(&state, &view, id).is_none())
        .map(|(id, _, _)| id);
    drop(view);
    if let Some(p) = same {
        return core.say(format!(
            "charter proposal {} already proposes this: `ratchet charter status {}`",
            hex::short(&p),
            hex::short(&p)
        ));
    }
    let body = fields([
        (0, Value::Bytes(kernel::CHARTER.to_vec())),
        (1, state.charter.root().value()),
        (2, state::rows(&change)),
        (
            3,
            Value::Array(contents.into_iter().map(Value::Bytes).collect()),
        ),
    ]);
    let size = cbor::encode(&body).len();
    if size + 1024 > kernel::event::MAX_BODY {
        return Err(Error::new(format!(
            "this change is {size} bytes encoded: a proposal's body is at most 64 KiB (formats §3). \
             Propose it in parts"
        )));
    }
    drop(state);
    let before = core.snapshot();
    let to = core.target();
    let mut made = None;
    core.publish(&me, &to, |_, signer| {
        made = Some(signer.sign("proposal", body.clone(), &[])?);
        Ok(questions.clone())
    })?;
    let p = made.ok_or_else(|| Error::new("nothing was signed"))?;
    core.say(format!(
        "proposed {} on the charter: {} entr{}",
        hex::short(&p),
        change.len(),
        if change.len() == 1 { "y" } else { "ies" }
    ))?;
    for l in lines(&change) {
        core.say(l)?;
    }
    core.say(format!(
        "the charter's rule decides it: approvals with `ratchet approve {}`, then `ratchet charter land {}`",
        hex::short(&p),
        hex::short(&p)
    ))?;
    core.fire(before, None, None)
}

fn status(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&[])?;
    let mut core = Core::open(ctx, &a)?;
    let state = core.load()?;
    let view = state.view()?;
    if let Some(given) = a.take() {
        let p = state
            .by_id("charter", &given)?
            .ok_or_else(|| Error::new(format!("`{given}` isn't a charter proposal's id here")))?;
        let (proposal, _) = state
            .proposal(&p)
            .ok_or_else(|| Error::new("the proposal isn't here"))?;
        let change = proposal.change.clone();
        let text = match landed(&state, &view, &p) {
            Some(b) => format!(
                "charter proposal {}: landed, as charter block {}",
                hex::short(&p),
                hex::short(&b)
            ),
            None => client::summary::Summary::of(&state, &view, &[], "charter", &p)?.text(),
        };
        drop(view);
        core.say(text)?;
        for l in lines(&change) {
            core.say(l)?;
        }
        return Ok(());
    }
    let mut said = Vec::new();
    for (id, p, under) in state.proposals("charter") {
        let word = if landed(&state, &view, &id).is_some() {
            "landed"
        } else if view.judge(&id).is_some_and(|j| j.open) {
            "open"
        } else {
            "closed"
        };
        let names: Vec<String> = p
            .change
            .iter()
            .map(|(n, _, _)| String::from_utf8_lossy(n).into_owned())
            .collect();
        said.push(format!(
            "{} by {}: {word}: {}",
            hex::short(&id),
            state.who(&under),
            names.join(", ")
        ));
    }
    drop(view);
    if said.is_empty() {
        return core.say("no charter proposals");
    }
    for s in said {
        core.say(s)?;
    }
    Ok(())
}

fn land(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&[])?;
    let mut core = Core::open(ctx, &a)?;
    // Always pushed: a charter block made apart could fork the charter.
    let remote = core.push.clone().unwrap_or_else(|| core.toml.remote());
    client::publish::pull(&core.store, &remote)?;
    let given = a
        .take()
        .ok_or_else(|| Error::new("land which charter proposal?"))?;
    let state = core.load()?;
    let me = core.me(&state)?;
    if !me.may("order", "charter") {
        return Err(Error::new(format!(
            "`{}` may not order the charter",
            me.label(&state)
        )));
    }
    let p = state
        .by_id("charter", &given)?
        .ok_or_else(|| Error::new(format!("`{given}` isn't a charter proposal's id here")))?;
    let view = state.view()?;
    if let Some(b) = landed(&state, &view, &p) {
        return core.say(format!(
            "charter proposal {} landed already, as charter block {}",
            hex::short(&p),
            hex::short(&b)
        ));
    }
    let (proposal, _) = state
        .proposal(&p)
        .ok_or_else(|| Error::new("the proposal isn't here"))?;
    let change = proposal.change.clone();
    let moved = change
        .iter()
        .any(|(name, from, _)| state.charter.manifest.get(name) != *from);
    if moved {
        return Err(Error::new(format!(
            "the charter changed under {} since it was proposed: propose again from ratchet.toml",
            hex::short(&p)
        )));
    }
    if !view.judge_made(&p, None, &me.grant).is_some_and(|j| j.open) {
        let why = client::summary::Summary::of(&state, &view, &[], "charter", &p)?.text();
        return Err(Error::new(format!(
            "charter proposal {} isn't open: the charter's rule doesn't allow it yet\n{why}",
            hex::short(&p)
        )));
    }
    let root = state
        .charter
        .manifest
        .apply(&change)
        .ok_or_else(|| Error::new("its change doesn't apply to the charter in force"))?
        .root(Root::Full);
    let body = charter_body(&state, &view, &[], &change, root, Some(p))?;
    drop(view);
    drop(state);
    let before = core.snapshot();
    let to = Target {
        remote: Some(remote),
        also: Vec::new(),
    };
    let mut made = None;
    core.publish(&me, &to, |_, signer| {
        made = Some(signer.sign("charter", body.clone(), &[p])?);
        Ok(Vec::new())
    })?;
    let block = made.ok_or_else(|| Error::new("nothing was signed"))?;
    core.say(format!(
        "landed charter proposal {} as charter block {}:",
        hex::short(&p),
        hex::short(&block)
    ))?;
    for l in lines(&change) {
        core.say(l)?;
    }
    core.fire(before, None, None)
}

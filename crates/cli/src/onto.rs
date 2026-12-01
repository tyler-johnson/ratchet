//! Landing onto a head that moved since a proposal's base, and the check of the landed tree after.
//!
//! The kernel lets a block land a proposal on a later head when the block makes exactly the proposal's
//! change, which applies there only if no name it changes moved since its base, and the decision is
//! open judged on the landed version (blocks §5, judging §7). Nothing tested that tree as a whole, so
//! a commons can name a check to run on it once it lands, and the outcome is recorded as a
//! `ratchet.check` event that `status` shows: a failing one names the landing that broke it.

use crate::core::Core;
use client::constitution::Toml;
use client::publish::{self, Target};
use client::sign::Me;
use client::state::{BlockInfo, State, short_rev};
use client::{Error, Result, hex};
use kernel::Digest;
use serde_json::{Value as Json, json};

/// The core's kind for a check of a landed tree.
pub(crate) const CHECK: &str = "ratchet.check";

/// Whether a commons lands only fast-forward, onto the block a proposal was based on:
/// `[commons.<name>] fast_forward_only = true`. Off by default.
pub(crate) fn fast_forward_only(toml: &Toml, commons: &str) -> bool {
    toml.commons_settings(commons)
        .get("fast_forward_only")
        .and_then(Json::as_bool)
        .unwrap_or(false)
}

/// The check a commons runs on the tree of a landing onto a moved head: `check_after_land`, the name
/// of an obligation whose `command` runs, or a command as a list. With its name, for the record.
pub(crate) fn after_land_check(
    toml: &Toml,
    commons: &str,
) -> Result<Option<(String, Vec<String>)>> {
    match toml.commons_settings(commons).get("check_after_land") {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(name)) => {
            let argv = toml
                .obligation
                .get(name)
                .and_then(|o| o.command.as_ref())
                .map(client::constitution::Command::argv)
                .filter(|a| !a.is_empty())
                .ok_or_else(|| {
                    Error::new(format!(
                        "[commons.{commons}] check_after_land names `{name}`, which is no [obligation.{name}] with a `command`"
                    ))
                })?;
            Ok(Some((name.clone(), argv)))
        }
        Some(Json::Array(a)) => {
            let argv: Vec<String> = a
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect();
            if argv.is_empty() || argv.len() != a.len() {
                return Err(Error::new(format!(
                    "[commons.{commons}] check_after_land: a list of strings, or an obligation's name"
                )));
            }
            Ok(Some((argv.join(" "), argv)))
        }
        Some(_) => Err(Error::new(format!(
            "[commons.{commons}] check_after_land: an obligation's name, or a command as a list"
        ))),
    }
}

/// A recorded check of a block's tree.
pub(crate) struct Check {
    pub(crate) id: Digest,
    pub(crate) block: Digest,
    pub(crate) height: usize,
    pub(crate) name: String,
    pub(crate) pass: bool,
    /// The proposal the block landed, and whether onto a head that moved since its base.
    pub(crate) proposal: Option<Digest>,
    pub(crate) onto: bool,
    pub(crate) by: String,
    pub(crate) time: i64,
}

/// Whether a grant's check counts: a seat's, not a share's, holding `order` on the commons. Whoever
/// may land there may say what landed is broken; the kernel admits the kind from anyone, so this is
/// the reader's rule (gap 15).
fn trusted(state: &State, grant: &Digest, commons: &str) -> bool {
    !state.is_share(grant)
        && state.seat_of(grant).is_some()
        && state
            .caps_of(grant)
            .iter()
            .any(|c| c.holds("order", commons))
}

/// The checks recorded for blocks on a commons' chain, from members who may order it, oldest first.
pub(crate) fn checks(state: &State, chain: &[BlockInfo], commons: &str) -> Vec<Check> {
    let mut out = Vec::new();
    for (l, body) in state.domain(CHECK) {
        if body.get("commons").and_then(Json::as_str) != Some(commons)
            || !trusted(state, &l.event.under, commons)
        {
            continue;
        }
        let Some(block) = body
            .get("block")
            .and_then(Json::as_str)
            .and_then(hex::parse_digest)
        else {
            continue;
        };
        let Some(b) = chain.iter().find(|b| b.id == block) else {
            continue;
        };
        let result = body.get("result").and_then(Json::as_str);
        if !matches!(result, Some("pass" | "fail")) {
            continue;
        }
        out.push(Check {
            id: l.id,
            block,
            height: b.height,
            name: body
                .get("check")
                .and_then(Json::as_str)
                .unwrap_or("check")
                .to_string(),
            pass: result == Some("pass"),
            proposal: b.report.as_ref().and_then(|r| r.proposal),
            onto: body.get("onto").and_then(Json::as_bool).unwrap_or(false),
            by: state.who(&l.event.under),
            time: l.time,
        });
    }
    out.sort_by_key(|c| (c.height, c.time, c.id));
    out
}

/// When the latest check on the chain failed: what broke, and the landing that did it, the lowest
/// failing check above the last that passed.
pub(crate) fn broken(checks: &[Check]) -> Option<String> {
    let latest = checks.last()?;
    if latest.pass {
        return None;
    }
    let last_pass = checks.iter().filter(|c| c.pass).map(|c| c.height).max();
    let first = checks
        .iter()
        .filter(|c| !c.pass && last_pass.is_none_or(|h| c.height > h))
        .min_by_key(|c| c.height)
        .unwrap_or(latest);
    let landing = match (first.proposal, first.onto) {
        (Some(p), true) => format!(", which landed {} onto a moved head", hex::short(&p)),
        (Some(p), false) => format!(", which landed {}", hex::short(&p)),
        (None, _) => String::new(),
    };
    let since = match last_pass {
        Some(h) => format!("; it last passed at height {h}"),
        None => String::new(),
    };
    Some(format!(
        "`{}` fails on the landed tree since block {} at height {}{landing} (by {}){since}. Revert that \
         landing or land a fix, then `ratchet check-landed`",
        first.name,
        hex::short(&first.block),
        first.height,
        first.by
    ))
}

/// The check of one block, as `status <p>` shows it for the proposal that block landed.
pub(crate) fn of_block(checks: &[Check], block: &Digest) -> Option<String> {
    let c = checks.iter().rev().find(|c| c.block == *block)?;
    Some(format!(
        "`{}` {} on the landed tree (by {})",
        c.name,
        if c.pass { "passed" } else { "failed" },
        c.by
    ))
}

/// Runs a check in a checkout of a revision the domain makes, with the environment plugins get: no
/// key passed by variable. Pass if it exits 0.
pub(crate) fn run(
    core: &mut Core,
    commons: &str,
    revision: &str,
    argv: &[String],
) -> Result<(bool, Option<i32>)> {
    let out = core.domain(commons, "checkout", json!({ "revision": revision }))?;
    let dir = out
        .get("dir")
        .and_then(Json::as_str)
        .ok_or_else(|| Error::new("the domain made no checkout"))?
        .to_string();
    let (program, args) = argv.split_first().ok_or_else(|| Error::new("no command"))?;
    let status = std::process::Command::new(program)
        .args(args)
        .current_dir(&dir)
        .env_clear()
        .envs(core.plugin_env())
        .status();
    let _ = core.domain(commons, "release", json!({ "dir": dir }));
    Ok(match status {
        Ok(s) => (s.success(), s.code()),
        Err(_) => (false, None),
    })
}

/// Records a check of a block's tree, published where `to` says.
#[allow(
    clippy::too_many_arguments,
    reason = "the fields of the record, each named"
)]
pub(crate) fn record(
    core: &Core,
    me: &Me,
    to: &Target,
    commons: &str,
    block: &BlockInfo,
    name: &str,
    onto: bool,
    outcome: (bool, Option<i32>),
) -> Result<Digest> {
    let body = json!({
        "commons": commons,
        "block": hex::digest(&block.id),
        "height": block.height,
        "revision": block.revision,
        "proposal": block.report.as_ref().and_then(|r| r.proposal).as_ref().map(hex::digest),
        "onto": onto,
        "check": name,
        "result": if outcome.0 { "pass" } else { "fail" },
        "exit": outcome.1,
    });
    let cbor = client::json::to_cbor(&body)?;
    let ids = publish::publish(&core.store, me, to, |_, signer| {
        signer.sign(CHECK, cbor.clone(), &[block.event])?;
        Ok(Vec::new())
    })?;
    ids.first()
        .copied()
        .ok_or_else(|| Error::new("the check wasn't recorded"))
}

/// A line for a check just run.
pub(crate) fn said(name: &str, block: &BlockInfo, pass: bool, id: &Digest) -> String {
    let at = format!(
        "block {} at height {}{}",
        hex::short(&block.id),
        block.height,
        block
            .revision
            .as_deref()
            .map(|r| format!(" ({})", short_rev(r)))
            .unwrap_or_default()
    );
    if pass {
        format!(
            "check `{name}` passed on the landed tree, {at}: recorded {}",
            hex::short(id)
        )
    } else {
        format!(
            "check `{name}` FAILED on the landed tree, {at}: recorded {}. The merged tree is broken; \
             revert that landing or land a fix",
            hex::short(id)
        )
    }
}

/// A proposal's summary under the commons' landing policy: off the head, fast-forward only says so.
pub(crate) fn summary(
    toml: &Toml,
    state: &State,
    view: &kernel::View,
    chain: &[BlockInfo],
    commons: &str,
    id: &Digest,
) -> Result<client::summary::Summary> {
    let mut s = client::summary::Summary::of(state, view, chain, commons, id)?;
    if fast_forward_only(toml, commons) {
        s.fast_forward_only();
    }
    Ok(s)
}

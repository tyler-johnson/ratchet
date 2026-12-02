//! `ratchet-live`: live checks as evidence. An intent's frozen criteria whose command starts with
//! `live:<tool>` need a machine's resources (a running stack, a browser) rather than a clean checkout,
//! so CI and `intent check` leave them alone; `ratchet live check`, on a machine that has the tool,
//! runs each one that is due under the tool's gates and lease (`ratchet-gate`), and signs one evidence
//! event per criterion through the core's evidence path, with what it read when it can say, so a later
//! revision that didn't change those names carries it with no run. Files a check leaves behind, as
//! screenshots, go to an artifact store, and the evidence's detail names each by digest and by a link
//! pinned to its content ([`store`]).
//!
//! It defines no kinds; it drafts `evidence`, which the core builds and the kernel judges.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and times in I/O code; nothing here is judged, and the kernel judges"
)]

pub mod check;
pub mod store;

use client::plugin::{self, Io, Plugin};
use client::protocol::{CommandDef, Describe, VERSION};
use client::{Error, Result};
use ratchet_http::Http;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Serves one request, reaching forges with the real client.
pub fn serve(io: &mut dyn Io, env: &BTreeMap<String, String>) {
    serve_with(io, env, Arc::new(ratchet_http::Ureq::new()));
}

/// Serves one request, reaching forges through `http`.
pub fn serve_with(io: &mut dyn Io, env: &BTreeMap<String, String>, http: Arc<dyn Http>) {
    plugin::serve(io, env, |p| handle(p, http));
}

fn describe() -> Json {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "live".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        roles: vec!["service".into()],
        commands: vec![
            CommandDef {
                name: "live".into(),
                about: "live plan|check [<proposal>]: run the live criteria that are due under their gates, and sign each".into(),
            },
            CommandDef {
                name: "artifact".into(),
                about: "artifact put <file>...: keep files in the artifact store, and print links pinned to their content".into(),
            },
        ],
        hooks: Vec::new(),
        config: Some("live".into()),
        kinds: Vec::new(),
        emits: vec!["evidence".into()],
        queries: Vec::new(),
    })
}

fn root(p: &Plugin) -> PathBuf {
    PathBuf::from(p.field("repo").unwrap_or("."))
}

fn handle(p: &mut Plugin, http: Arc<dyn Http>) -> Result<Json> {
    match p.op() {
        "describe" => Ok(describe()),
        "command" => {
            // `ratchet live <sub> ...` reaches this plugin as the command `<sub>`, being its own name;
            // `ratchet artifact <sub> ...`, a command it declares, as `artifact` with `<sub>` first.
            let mut args = p.args();
            let given = p.field("command").unwrap_or("").to_string();
            let (command, sub) = match given.as_str() {
                "artifact" | "live" => (
                    given.clone(),
                    if args.is_empty() {
                        "plan".to_string()
                    } else {
                        args.remove(0)
                    },
                ),
                "" => ("live".to_string(), "plan".to_string()),
                _ => ("live".to_string(), given.clone()),
            };
            match (command.as_str(), sub.as_str()) {
                ("live", "plan") => live(p, &args, false, http),
                ("live", "check") => live(p, &args, true, http),
                ("artifact", "put") => artifact_put(p, &args, http),
                (c, sub) => Err(Error::new(format!(
                    "no `{c} {sub}`: live plan|check, artifact put"
                ))),
            }
        }
        "hook" => Ok(json!({})),
        other => Err(Error::new(format!("ratchet-live doesn't answer `{other}`"))),
    }
}

fn store_of(p: &Plugin, http: Arc<dyn Http>) -> Result<Option<store::Store>> {
    let t = p.config().get("artifacts").cloned().unwrap_or(Json::Null);
    store::Store::from_config(&t, &p.env, &root(p), http)
}

/// The machine's gates: `[gate]`, asked of `ratchet-gate`, with the machine's local file over it.
fn gates(p: &mut Plugin) -> Result<ratchet_gate::Config> {
    let got = p.ask("query", json!({ "plugin": "gate", "method": "config" }))?;
    let section = got.get("section").cloned().unwrap_or(Json::Null);
    ratchet_gate::Config::load(&section, &p.env, &root(p))
}

fn targets(p: &mut Plugin, given: Option<&String>) -> Result<Vec<Json>> {
    let all = match given {
        Some(g) => {
            let mut st = p.ask("status", json!({ "proposal": g }))?;
            if st.is_null() {
                st = p.ask("status", json!({ "revision": g }))?;
            }
            if st.is_null() {
                return Err(Error::new(format!("`{g}` names no proposal here")));
            }
            vec![st]
        }
        None => p
            .ask("proposals", json!({}))?
            .as_array()
            .cloned()
            .unwrap_or_default(),
    };
    Ok(all
        .into_iter()
        .filter(|st| st.get("share").is_some_and(|s| !s.is_null()))
        .filter(|st| st.get("landed").is_none_or(Json::is_null))
        .collect())
}

fn live(p: &mut Plugin, args: &[String], run: bool, http: Arc<dyn Http>) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["json"]);
    if run && p.var("RATCHET_SIGNING_KEY_IN_ENV").is_some() {
        return Err(Error::new(
            "the signing key is in this process's environment, where the proposal's code could read it: \
             run live checks with a key file or the signer, not --key-env",
        ));
    }
    let split = |k: &str| -> Vec<String> {
        opts.get(k)
            .map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let o = check::Opts {
        reads: split("reads"),
        only: split("only"),
        wait: match opts.get("wait") {
            Some(w) => Some(Duration::from_secs(
                w.parse().map_err(|_| Error::new("--wait <seconds>"))?,
            )),
            None => None,
        },
    };
    let summaries = targets(p, pos.first())?;
    let mut rows = Vec::new();
    let mut drafts = Vec::new();
    let mut deferred = Vec::new();
    let (gates, store) = if run {
        (Some(gates(p)?), store_of(p, http)?)
    } else {
        (None, None)
    };
    if let Some(g) = &gates {
        let mut said = Vec::new();
        for line in ratchet_gate::lease::reap(g, &mut |l| said.push(l.to_string()))? {
            said.push(line);
        }
        for l in said {
            p.say(format!("live: {l}"))?;
        }
    }
    for summary in &summaries {
        let items = check::plan(p, summary)?;
        for i in &items {
            let picked = o.only.is_empty() || o.only.contains(&i.id);
            if !picked {
                continue;
            }
            rows.push(json!({
                "proposal": i.proposal, "id": i.id, "obligation": i.obligation, "state": i.state,
                "plan": i.plan, "why": i.why, "tool": i.row.get("tool"),
            }));
            if !opts.contains_key("json") && (i.plan != "run" || !run) {
                let what = match i.plan.as_str() {
                    "run" => format!("{}: would run", i.state),
                    _ => i.why.clone(),
                };
                p.say(format!("live: {} {}: {what}", i.short, i.id))?;
            }
        }
        if let Some(g) = &gates {
            let out = check::run(p, summary, &items, &o, g, store.as_ref())?;
            drafts.extend(out.drafts);
            deferred.extend(out.deferred);
        }
    }
    if opts.contains_key("json") {
        p.say(Json::Array(rows.clone()).to_string())?;
    } else if rows.is_empty() {
        p.say("live: no live criteria on an open proposal here")?;
    }
    let n = drafts.len();
    if n > 0 {
        p.sign(drafts)?;
    }
    for d in &deferred {
        p.say(format!("live: deferred: {d}"))?;
    }
    let mut done = json!({ "criteria": rows, "signed": n, "deferred": deferred });
    if !deferred.is_empty()
        && let Some(obj) = done.as_object_mut()
    {
        obj.insert("exit_status".into(), json!(ratchet_gate::DEFER));
    }
    Ok(done)
}

fn artifact_put(p: &mut Plugin, args: &[String], http: Arc<dyn Http>) -> Result<Json> {
    let (pos, opts) = plugin::flags(args, &["json"]);
    if pos.is_empty() {
        return Err(Error::new("artifact put <file>..."));
    }
    let store = store_of(p, http)?.ok_or_else(|| {
        Error::new("no artifact store: [live.artifacts] store = \"git\", \"github\", \"dir\" or \"command\"")
    })?;
    let cwd = p.var("PWD").map(PathBuf::from).unwrap_or_else(|| root(p));
    let mut out = Vec::new();
    for f in &pos {
        let path = if Path::new(f).is_relative() {
            cwd.join(f)
        } else {
            PathBuf::from(f)
        };
        let a = store.put(&path)?;
        if !opts.contains_key("json") {
            p.say(format!("{} {} {}", a.digest, a.link, a.name))?;
        }
        out.push(a.json());
    }
    if opts.contains_key("json") {
        p.say(Json::Array(out.clone()).to_string())?;
    }
    Ok(json!({ "artifacts": out }))
}

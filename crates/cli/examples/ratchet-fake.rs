//! A plugin for the protocol's tests, run as a real process: `ratchet-fake --name N [--mode M]`.
//! It logs each hook it gets to `$FAKE_LOG`, drafts good and bad events, sleeps, and reports whether a
//! key reached its environment. Modes: `ok`, `v2` (speaks another protocol), `wrong-kind` (defines a
//! kind outside its namespace), `silent` (answers nothing).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test fixture"
)]

use client::plugin::{self, Plugin, Stdio};
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use serde_json::{Value, json};
use std::io::Write;

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn main() {
    let name = arg("--name").unwrap_or_else(|| "fake".into());
    let mode = arg("--mode").unwrap_or_else(|| "ok".into());
    if mode == "silent" {
        std::thread::sleep(std::time::Duration::from_secs(30));
        return;
    }
    let env = std::env::vars().collect();
    plugin::serve(&mut Stdio, &env, |p| handle(p, &name, &mode));
}

fn describe(name: &str, mode: &str) -> Value {
    let note = if mode == "wrong-kind" {
        "signal".to_string()
    } else {
        format!("x-test.{name}-note")
    };
    plugin::describe(&Describe {
        protocol: if mode == "v2" { 2 } else { VERSION },
        name: name.into(),
        version: "9.9.9".into(),
        roles: vec!["service".into()],
        commands: vec![CommandDef {
            name: format!("{name}-cmd"),
            about: "a declared command".into(),
        }],
        hooks: vec![
            "after-land".into(),
            "status-changed".into(),
            "signal-added".into(),
            "after-sync".into(),
        ],
        config: Some(name.into()),
        kinds: vec![
            KindDef {
                name: note.clone(),
                schema: json!({ "type": "object", "required": ["text"], "additionalProperties": false,
                                "properties": { "text": { "type": "string", "maxLength": 20 } } }),
                trust: Some("member".into()),
                ..Default::default()
            },
            KindDef {
                name: format!("x-test.{name}-gated"),
                schema: json!({ "type": "object" }),
                requires: Some("refine".into()),
                ..Default::default()
            },
        ],
        emits: vec![note, format!("x-test.{name}-gated")],
        ..Default::default()
    })
}

fn handle(p: &mut Plugin, name: &str, mode: &str) -> client::Result<Value> {
    let note = format!("x-test.{name}-note");
    match p.op() {
        "describe" => Ok(describe(name, mode)),
        "hook" => {
            if let Some(log) = p.var("FAKE_LOG") {
                let mut f = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log)?;
                writeln!(f, "{} {name}", p.field("hook").unwrap_or("?"))?;
            }
            Ok(json!({}))
        }
        "command" => match p.args().first().map(String::as_str).or(p.field("command")) {
            Some("note") => {
                Ok(json!({ "drafts": [ { "kind": note, "body": { "text": "fine" } } ] }))
            }
            Some("too-long") => Ok(
                json!({ "drafts": [ { "kind": note, "body": { "text": "far more than twenty characters" } } ] }),
            ),
            Some("extra") => Ok(
                json!({ "drafts": [ { "kind": note, "body": { "text": "a", "secret": "b" } } ] }),
            ),
            Some("undeclared") => {
                Ok(json!({ "drafts": [ { "kind": "x-test.other", "body": {} } ] }))
            }
            Some("gated") => {
                Ok(json!({ "drafts": [ { "kind": format!("x-test.{name}-gated"), "body": {} } ] }))
            }
            Some("sleep") => {
                std::thread::sleep(std::time::Duration::from_secs(5));
                Ok(json!({}))
            }
            Some("env") => {
                let keys: Vec<&String> = p.env.keys().filter(|k| k.contains("KEY")).collect();
                p.say(format!("keys in my environment: {keys:?}"))?;
                Ok(json!({}))
            }
            Some("ask") => {
                let ledger = p.ask("ledger", json!({}))?;
                p.say(format!("ledger seats: {}", ledger["seats"]))?;
                Ok(json!({}))
            }
            other => Err(client::Error::new(format!("fake has no {other:?}"))),
        },
        other => Err(client::Error::new(format!("fake doesn't answer {other}"))),
    }
}

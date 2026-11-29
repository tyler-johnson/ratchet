//! `ratchet plugins`: the plugins a repository can run, and `plugins new`, a working plugin to start
//! from in Python, TypeScript or Rust, with that language's protocol helpers beside it.

use crate::Ctx;
use crate::args::Args;
use crate::core::Core;
use client::{Error, Result};
use std::path::PathBuf;

const PYTHON_SDK: &str = include_str!("../../../plugins/sdk/python/ratchet_plugin.py");
const TYPESCRIPT_SDK: &str = include_str!("../../../plugins/sdk/typescript/ratchet_plugin.ts");

pub(crate) fn plugins(ctx: &mut Ctx, mut a: Args) -> Result<()> {
    a.only(&["lang", "role", "dir"])?;
    match a.take().as_deref() {
        None | Some("list") => {
            let mut core = Core::open(ctx, &a)?;
            for row in crate::commands::plugin_rows(&mut core) {
                core.say(row)?;
            }
            Ok(())
        }
        Some("new") => {
            let name = a
                .take()
                .ok_or_else(|| Error::new("plugins new <name> --lang python|typescript|rust"))?;
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                return Err(Error::new(
                    "a plugin's name is lowercase letters, digits and `-`",
                ));
            }
            let lang = a.opt("lang").unwrap_or("python");
            let role = a.opt("role").unwrap_or("source");
            if !client::protocol::ROLES.contains(&role) {
                return Err(Error::new(format!(
                    "--role is one of {:?}",
                    client::protocol::ROLES
                )));
            }
            let dir = a.opt("dir").map_or_else(
                || ctx.env.cwd.join(format!("ratchet-{name}")),
                |d| ctx.env.cwd.join(d),
            );
            let files = files(&name, lang, role)?;
            if dir.exists() && std::fs::read_dir(&dir)?.next().is_some() {
                return Err(Error::new(format!("{} isn't empty", dir.display())));
            }
            for (path, text) in &files {
                let p: PathBuf = dir.join(path);
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&p, text)?;
                ctx.say(format!("wrote {}", p.display()))?;
            }
            let run = match lang {
                "python" => format!(
                    "[\"python\", \"{}/ratchet_{}.py\"]",
                    dir.display(),
                    name.replace('-', "_")
                ),
                "typescript" => format!(
                    "[\"node\", \"--experimental-strip-types\", \"{}/ratchet-{name}.ts\"]",
                    dir.display()
                ),
                _ => format!("\"{}/target/release/ratchet-{name}\"", dir.display()),
            };
            ctx.say(format!(
                "Then add it to ratchet.toml: [plugins] {name} = {}",
                run.replace('\\', "/")
            ))
        }
        Some(other) => Err(Error::new(format!("no `plugins {other}`: list or new"))),
    }
}

/// The files of a new plugin, by path.
pub(crate) fn files(name: &str, lang: &str, role: &str) -> Result<Vec<(String, String)>> {
    let module = name.replace('-', "_");
    let kind = format!("x-team.{name}");
    let readme = format!(
        "# ratchet-{name}\n\nA {role} plugin for ratchet, from `ratchet plugins new`. It speaks protocol 1 \
         (docs/plugins.md): `describe`, the command `hello`, and for a source the command `pull`, which drafts \
         one `{kind}` event and asks the core to sign it.\n\nIt never holds a key: the core checks each draft \
         against the schema below and the constitution, and signs it.\n"
    );
    Ok(match lang {
        "python" => vec![
            (
                format!("ratchet_{module}.py"),
                PYTHON
                    .replace("@NAME@", name)
                    .replace("@ROLE@", role)
                    .replace("@KIND@", &kind),
            ),
            ("ratchet_plugin.py".into(), PYTHON_SDK.to_string()),
            ("README.md".into(), readme),
        ],
        "typescript" => vec![
            (
                format!("ratchet-{name}.ts"),
                TYPESCRIPT
                    .replace("@NAME@", name)
                    .replace("@ROLE@", role)
                    .replace("@KIND@", &kind),
            ),
            ("ratchet_plugin.ts".into(), TYPESCRIPT_SDK.to_string()),
            ("README.md".into(), readme),
        ],
        "rust" => vec![
            ("Cargo.toml".into(), RUST_TOML.replace("@NAME@", name)),
            (
                "src/main.rs".into(),
                RUST.replace("@NAME@", name)
                    .replace("@ROLE@", role)
                    .replace("@KIND@", &kind),
            ),
            ("README.md".into(), readme),
        ],
        other => {
            return Err(Error::new(format!(
                "no template for `{other}`: python, typescript or rust"
            )));
        }
    })
}

const PYTHON: &str = r#"#!/usr/bin/env python3
"""ratchet-@NAME@: a @ROLE@ plugin (docs/plugins.md)."""

import time

from ratchet_plugin import describe, draft, serve

KIND = "@KIND@"
SCHEMA = {
    "type": "object",
    "required": ["external_id", "summary"],
    "additionalProperties": False,
    "properties": {
        "external_id": {"type": "string", "maxLength": 200},
        "summary": {"type": "string", "maxLength": 140},
    },
}


def handle(p):
    if p.op == "describe":
        return describe(
            "@NAME@",
            roles=["@ROLE@"],
            commands=[("hello", "say hello, and what ledger this is"), ("pull", "draft one example event")],
            config="@NAME@",
            kinds=[{"name": KIND, "schema": SCHEMA, "trust": "member", "about": "an example"}],
            emits=[KIND],
        )
    if p.op == "command" and p.command == "hello":
        ledger = p.ask("ledger")
        p.say("hello from @NAME@, on ledger %s" % ledger["id"][:12])
        return {}
    if p.op == "command" and p.command == "pull":
        body = {"external_id": "example-%d" % int(time.time()), "summary": "an example from @NAME@"}
        signed = p.sign([draft(KIND, body, dedupe=["external_id"])])
        p.say("signed %s" % signed[0]["id"][:12])
        return {}
    raise RuntimeError("@NAME@ has no %s %s" % (p.op, p.command))


if __name__ == "__main__":
    serve(handle)
"#;

const TYPESCRIPT: &str = r#"// ratchet-@NAME@: a @ROLE@ plugin (docs/plugins.md).
// Run with: node --experimental-strip-types ratchet-@NAME@.ts

import { describe, draft, serve, Plugin } from "./ratchet_plugin.ts";

const KIND = "@KIND@";
const SCHEMA = {
  type: "object",
  required: ["external_id", "summary"],
  additionalProperties: false,
  properties: {
    external_id: { type: "string", maxLength: 200 },
    summary: { type: "string", maxLength: 140 },
  },
};

async function handle(p: Plugin) {
  if (p.op === "describe") {
    return describe({
      name: "@NAME@",
      roles: ["@ROLE@"],
      commands: [
        { name: "hello", about: "say hello, and what ledger this is" },
        { name: "pull", about: "draft one example event" },
      ],
      config: "@NAME@",
      kinds: [{ name: KIND, schema: SCHEMA, trust: "member", about: "an example" }],
      emits: [KIND],
    });
  }
  if (p.op === "command" && p.command === "hello") {
    const ledger = await p.ask("ledger");
    p.say(`hello from @NAME@, on ledger ${String(ledger.id).slice(0, 12)}`);
    return {};
  }
  if (p.op === "command" && p.command === "pull") {
    const body = { external_id: `example-${Date.now()}`, summary: "an example from @NAME@" };
    const signed = await p.sign([draft(KIND, body, [], ["external_id"])]);
    p.say(`signed ${String(signed[0].id).slice(0, 12)}`);
    return {};
  }
  throw new Error(`@NAME@ has no ${p.op} ${p.command}`);
}

serve(handle);
"#;

const RUST_TOML: &str = r#"[package]
name = "ratchet-@NAME@"
version = "0.1.0"
edition = "2024"

[dependencies]
# The protocol's Rust end, from the ratchet repository: set the git URL and revision you build from.
client = { git = "RATCHET_GIT", rev = "RATCHET_REV" }
serde_json = "1"
"#;

const RUST: &str = r#"//! ratchet-@NAME@: a @ROLE@ plugin (docs/plugins.md).

use client::plugin::{self, Plugin, Stdio};
use client::protocol::{CommandDef, Describe, KindDef, VERSION};
use serde_json::{Value, json};

const KIND: &str = "@KIND@";

fn describe() -> Value {
    plugin::describe(&Describe {
        protocol: VERSION,
        name: "@NAME@".into(),
        version: "0.1.0".into(),
        roles: vec!["@ROLE@".into()],
        commands: vec![
            CommandDef { name: "hello".into(), about: "say hello".into() },
            CommandDef { name: "pull".into(), about: "draft one example event".into() },
        ],
        config: Some("@NAME@".into()),
        kinds: vec![KindDef {
            name: KIND.into(),
            schema: json!({
                "type": "object", "required": ["external_id", "summary"], "additionalProperties": false,
                "properties": { "external_id": { "type": "string", "maxLength": 200 },
                                "summary": { "type": "string", "maxLength": 140 } }
            }),
            trust: Some("member".into()),
            ..Default::default()
        }],
        emits: vec![KIND.into()],
        ..Default::default()
    })
}

fn handle(p: &mut Plugin) -> client::Result<Value> {
    match (p.op(), p.field("command")) {
        ("describe", _) => Ok(describe()),
        ("command", Some("hello")) => {
            let ledger = p.ask("ledger", json!({}))?;
            p.say(format!("hello from @NAME@, on ledger {}", ledger["id"]))?;
            Ok(json!({}))
        }
        ("command", Some("pull")) => {
            let body = json!({ "external_id": "example-1", "summary": "an example from @NAME@" });
            p.sign(vec![json!({ "kind": KIND, "body": body, "dedupe": ["external_id"] })])?;
            Ok(json!({}))
        }
        (op, c) => Err(client::Error::new(format!("@NAME@ has no {op} {c:?}"))),
    }
}

fn main() {
    let env = std::env::vars().collect();
    plugin::serve(&mut Stdio, &env, handle);
}
"#;

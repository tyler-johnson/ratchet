//! The plugin protocol, version 1 (`docs/plugins.md`). A plugin is an executable that speaks JSON, one
//! message a line, over stdin and stdout; stderr is its own. The core writes one request; the plugin may
//! write `{"say": text}`, ask the core `{"ask": method, "id": n, "params": {...}}` and read the reply
//! `{"id": n, "result": ...}` or `{"id": n, "error": text}` on stdin, and ends with `{"done": result}`
//! or `{"error": text}`.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

/// The protocol's version. A plugin whose `describe` names another is refused.
pub const VERSION: u64 = 1;

/// Hooks the core calls, in the order they fire after a command: `after-land`, then `status-changed`
/// for each proposal whose state moved, then `signal-added` for each new trusted signal, then
/// `after-sync`. `before-propose` goes only to a commons' domain.
pub const HOOKS: &[&str] = &[
    "before-propose",
    "after-land",
    "status-changed",
    "signal-added",
    "after-sync",
];

/// What a plugin may be: a domain (what a commons' versions are), a service (an outside system it
/// mirrors to), a source (outside data it brings in as signals) and a process (kinds of the process
/// layer, as signals and intents), and an agent (something that does a role's work: a coding agent run
/// in a session here, or one hosted elsewhere; `docs/plugins.md` §8a).
pub const ROLES: &[&str] = &["domain", "service", "source", "process", "agent"];

/// Kinds of the process layer (`docs/building-on.md`), which only a plugin with the `process` role may
/// define.
pub const PROCESS_KINDS: &[&str] = &[
    "signal",
    "problem",
    "intent",
    "criterion",
    "target",
    "finding",
    "round",
];

/// A command a plugin adds: `ratchet <name> ...`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CommandDef {
    /// Its name.
    pub name: String,
    /// One line about it.
    #[serde(default)]
    pub about: String,
}

/// A kind of event a plugin defines.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct KindDef {
    /// Its name: the plugin's own (`<plugin>` or `<plugin>.<x>`), a process kind, or `x-<org>.<name>`.
    pub name: String,
    /// The JSON schema every draft's body must meet (the subset in `schema`).
    #[serde(default)]
    pub schema: Json,
    /// Whose events of it readers trust: `source` (only seats of `[source.*]` listing the kind) or
    /// `member` (any seat of the ledger, and shares under them).
    #[serde(default)]
    pub trust: Option<String>,
    /// A capability action its signer must hold on the commons, as `refine`. The client checks it.
    #[serde(default)]
    pub requires: Option<String>,
    /// One line about it.
    #[serde(default)]
    pub about: String,
}

/// What `describe` answers.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Describe {
    /// The protocol version it speaks.
    pub protocol: u64,
    /// Its name.
    pub name: String,
    /// Its own version.
    #[serde(default)]
    pub version: String,
    /// Its roles.
    #[serde(default)]
    pub roles: Vec<String>,
    /// Commands it adds.
    #[serde(default)]
    pub commands: Vec<CommandDef>,
    /// Hooks it wants.
    #[serde(default)]
    pub hooks: Vec<String>,
    /// The `ratchet.toml` section it reads.
    #[serde(default)]
    pub config: Option<String>,
    /// Kinds it defines.
    #[serde(default)]
    pub kinds: Vec<KindDef>,
    /// Kinds it drafts, its own or others'.
    #[serde(default)]
    pub emits: Vec<String>,
    /// Queries it answers for other plugins, through the core.
    #[serde(default)]
    pub queries: Vec<String>,
}

impl Describe {
    /// Whether it has a role.
    pub fn is(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role)
    }

    /// Whether it declares a hook.
    pub fn wants(&self, hook: &str) -> bool {
        self.hooks.iter().any(|h| h == hook)
    }

    /// Why it can't be used, if it can't.
    pub fn problem(&self) -> Option<String> {
        if self.protocol != VERSION {
            return Some(format!(
                "`{}` speaks protocol {}, and this ratchet speaks {VERSION}: update one of them",
                self.name, self.protocol
            ));
        }
        for r in &self.roles {
            if !ROLES.contains(&r.as_str()) {
                return Some(format!("`{}` declares an unknown role `{r}`", self.name));
            }
        }
        for h in &self.hooks {
            if !HOOKS.contains(&h.as_str()) {
                return Some(format!("`{}` asks for an unknown hook `{h}`", self.name));
            }
        }
        for k in &self.kinds {
            if !may_define(&self.name, self.is("process"), &k.name) {
                return Some(format!(
                    "`{}` may not define the kind `{}`: a plugin defines `{0}` and `{0}.*`, a process plugin the \
                     process kinds, and a team `x-<org>.<name>`",
                    self.name, k.name
                ));
            }
            if let Some(e) = crate::schema::unsupported(&k.schema) {
                return Some(format!("`{}`'s schema for `{}`: {e}", self.name, k.name));
            }
        }
        None
    }
}

/// Whether a plugin may define a kind. Namespaces keep two plugins from meaning different things by
/// one name: a plugin's own name, the process kinds for a process plugin, and `x-<org>.` for a team's
/// private kinds. `ratchet.` is the core's, and the kernel's kinds are nobody's.
pub fn may_define(plugin: &str, process: bool, kind: &str) -> bool {
    const KERNEL: &[&str] = &[
        "proposal",
        "ruling",
        "obligation",
        "evidence",
        "vouch",
        "charter",
        "block",
        "share",
        "unshare",
        "verdict",
        "certificate",
        "attest",
    ];
    if KERNEL.contains(&kind) || kind.starts_with("ratchet.") {
        return false;
    }
    if kind == plugin
        || kind
            .strip_prefix(plugin)
            .is_some_and(|r| r.starts_with('.'))
    {
        return true;
    }
    if PROCESS_KINDS.contains(&kind) {
        return process;
    }
    kind.strip_prefix("x-")
        .and_then(|r| r.split_once('.'))
        .is_some_and(|(org, name)| !org.is_empty() && !name.is_empty())
}

/// The first line the core writes.
pub fn request(op: &str, fields: Json) -> Json {
    let mut out = serde_json::json!({ "protocol": VERSION, "op": op });
    if let (Some(o), Json::Object(f)) = (out.as_object_mut(), fields) {
        o.extend(f);
    }
    out
}

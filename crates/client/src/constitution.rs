//! `ratchet.toml`: a small constitution turned into a genesis (formats §9), the settings the core reads
//! on every run, and each plugin's own section, passed to it as JSON. And the other way: what a genesis
//! says, read back through the kernel.

use crate::keys::{self, public_text};
use crate::{Error, Result, hex, rules};
use kernel::cbor::{self, Map, Value};
use kernel::id::Digest;
use kernel::scope::Range;
use kernel::{Genesis, Manifest, Obligation, PublicKey, Root, Rule};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The file's name, at the repository's root.
pub const FILE: &str = "ratchet.toml";
/// The purpose of an obligation's question, by digest.
pub const QUESTION: &str = "application/vnd.ratchet.question.v1+text";

/// Content kept by digest: `(digest, bytes)`.
pub type Kept = Vec<(Digest, Vec<u8>)>;
/// Content kept by one digest, if any.
pub type One = Option<(Digest, Vec<u8>)>;

/// The whole file. Sections the core doesn't read belong to plugins.
#[derive(Deserialize, Default, Clone)]
pub struct Toml {
    /// The ledger's nonce and kernel versions.
    pub ledger: Option<LedgerT>,
    /// The seats.
    #[serde(default)]
    pub seat: Vec<SeatT>,
    /// Each commons: its rule, its domain, and the domain's settings for it.
    #[serde(default)]
    pub commons: BTreeMap<String, CommonsT>,
    /// The charter's rule.
    pub charter: Option<CharterT>,
    /// Obligations in the charter.
    #[serde(default)]
    pub obligation: BTreeMap<String, ObligationT>,
    /// Where `sync` goes.
    #[serde(default)]
    pub sync: SyncT,
    /// Plugins by name: `""` finds `ratchet-<name>` on the `PATH`, a string is a path, a list a command.
    #[serde(default)]
    pub plugins: BTreeMap<String, PluginT>,
    /// Sources of signals: each signs with its own seat's key.
    #[serde(default)]
    pub source: BTreeMap<String, SourceT>,
    /// Every section, as written, for plugins.
    #[serde(skip)]
    pub raw: toml::Table,
}

/// `[ledger]`.
#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub struct LedgerT {
    /// At least 32 hex digits.
    pub nonce: Option<String>,
    /// Kernel versions, `[1]` by default.
    pub kernel: Option<Vec<i64>>,
}

/// `[[seat]]`.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct SeatT {
    /// Its name.
    pub name: String,
    /// `ed25519:<hex>`.
    pub key: String,
    /// Capabilities, `"action commons [names]"`.
    pub caps: Vec<String>,
    /// Whether it is a root; true by default.
    pub root: Option<bool>,
    /// Whether it may share; false by default.
    pub may_share: Option<bool>,
}

/// `[commons.<name>]`.
#[derive(Deserialize, Clone)]
pub struct CommonsT {
    /// Its rule.
    pub rule: String,
    /// The domain plugin that knows what its versions are, as `git`.
    pub domain: Option<String>,
    /// Everything else: the domain's settings for this commons, as `branch`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, toml::Value>,
}

/// `[charter]`.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct CharterT {
    /// Its rule.
    pub rule: String,
}

/// A command, as a line or a list.
#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum Command {
    /// Split at spaces.
    Line(String),
    /// As given.
    Argv(Vec<String>),
}

impl Command {
    /// As a list.
    pub fn argv(&self) -> Vec<String> {
        match self {
            Command::Line(line) => line.split_whitespace().map(str::to_string).collect(),
            Command::Argv(argv) => argv.clone(),
        }
    }
}

/// `[obligation.<name>]`.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct ObligationT {
    /// Its commons.
    pub commons: String,
    /// Its names, `*` by default.
    pub names: Option<String>,
    /// The evidence kinds that count.
    pub kinds: Vec<String>,
    /// Whose evidence counts, a seat pattern.
    pub by: Option<String>,
    /// How many voices.
    pub at_least: Option<i64>,
    /// Who is set apart.
    pub apart: Option<String>,
    /// What is checked, kept by digest.
    pub question: Option<String>,
    /// What CI runs for it. Not in genesis.
    pub command: Option<Command>,
    /// What its command reads, as name patterns, for evidence a seat with `narrow/<kind>` gives: so a
    /// pass carries to every version where those names are unchanged. Not in genesis.
    pub reads: Option<Vec<String>>,
}

/// `[sync]`.
#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub struct SyncT {
    /// The remote, `origin` by default.
    pub remote: Option<String>,
}

/// How to run a plugin.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum PluginT {
    /// `""`: `ratchet-<name>` on the `PATH`; else a path to the executable.
    Path(String),
    /// A command and its first arguments, as `["python", "plugins/x.py"]`.
    Argv(Vec<String>),
}

/// `[source.<name>]`: a plugin that brings outside data in, signing with its own seat.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct SourceT {
    /// The seat it signs as.
    pub seat: String,
    /// The plugin, if not named like the source.
    pub plugin: Option<String>,
    /// An environment variable holding its key.
    pub key_env: Option<String>,
    /// A key file, outside the repository.
    pub key_file: Option<String>,
    /// The kinds it may emit. The kernel admits unknown kinds from anyone: this list is the client's.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Whether it may store content beyond an id, a digest and a short summary. False by default.
    pub store_content: Option<bool>,
}

impl Toml {
    /// Reads the file.
    pub fn parse(text: &str) -> Result<Toml> {
        let mut toml: Toml =
            toml::from_str(text).map_err(|e| Error::new(format!("{FILE}: {e}")))?;
        toml.raw = toml::from_str(text).map_err(|e| Error::new(format!("{FILE}: {e}")))?;
        Ok(toml)
    }

    /// The remote `sync` uses.
    pub fn remote(&self) -> String {
        self.sync.remote.clone().unwrap_or_else(|| "origin".into())
    }

    /// The commons a command is about when none is named: the only one, or `main`.
    pub fn default_commons(&self) -> String {
        if self.commons.len() == 1
            && let Some(name) = self.commons.keys().next()
        {
            return name.clone();
        }
        "main".into()
    }

    /// A plugin's section, as JSON: `{}` if there is none.
    pub fn section(&self, name: &str) -> serde_json::Value {
        self.raw
            .get(name)
            .and_then(|v| serde_json::to_value(v).ok())
            .unwrap_or_else(|| serde_json::json!({}))
    }

    /// A commons' settings for its domain, as JSON.
    pub fn commons_settings(&self, commons: &str) -> serde_json::Value {
        self.commons
            .get(commons)
            .and_then(|c| serde_json::to_value(&c.extra).ok())
            .unwrap_or_else(|| serde_json::json!({}))
    }

    /// The source a plugin is, if it is one.
    pub fn source_of_plugin(&self, plugin: &str) -> Option<(&String, &SourceT)> {
        self.source
            .iter()
            .find(|(name, s)| s.plugin.as_deref().unwrap_or(name.as_str()) == plugin)
    }

    /// The genesis this file describes, with the question texts to keep by digest.
    pub fn genesis(&self) -> Result<(Vec<u8>, Kept)> {
        let nonce = self
            .ledger
            .as_ref()
            .and_then(|l| l.nonce.clone())
            .ok_or_else(|| {
                Error::new(format!(
                    "{FILE} has no [ledger] nonce: run `ratchet init --new-nonce` once, and commit the file"
                ))
            })?;
        let nonce = hex::decode(&nonce)
            .filter(|n| n.len() >= 16)
            .ok_or_else(|| Error::new("[ledger] nonce is at least 32 hex digits"))?;
        let versions = self
            .ledger
            .as_ref()
            .and_then(|l| l.kernel.clone())
            .unwrap_or_else(|| vec![1]);
        let (entries, details) = self.entries()?;
        let mut charter_map = Map::new();
        for (name, value) in &entries {
            if !charter_map.insert(
                Value::Bytes(name.as_bytes().to_vec()),
                Value::Bytes(cbor::encode(value)),
            ) {
                return Err(Error::new(format!("`{name}` is written twice")));
            }
        }
        let bytes = cbor::encode(&fields([
            (0, Value::Int(kernel::genesis::PROTOCOL)),
            (1, Value::Int(1)),
            (
                2,
                Value::Array(versions.into_iter().map(Value::Int).collect()),
            ),
            (3, Value::Map(charter_map)),
            (6, Value::Bytes(nonce)),
        ]));
        Ok((bytes, details))
    }

    /// The charter entries the file writes, by name, and the questions its obligations ask: genesis's,
    /// and after `init`, what `ratchet charter` compares with the charter in force.
    pub fn entries(&self) -> Result<(Vec<(String, Value)>, Kept)> {
        let mut entries: Vec<(String, Value)> = Vec::new();
        let mut details = Vec::new();
        if self.seat.is_empty() {
            return Err(Error::new(format!("{FILE} has no [[seat]]")));
        }
        for seat in &self.seat {
            if seat.key.trim().is_empty() || seat.key.contains("REPLACE") {
                return Err(Error::new(format!(
                    "seat `{}` has no key yet: its holder runs `ratchet key new` and sends the public key",
                    seat.name
                )));
            }
            let key = keys::parse_public(&seat.key)?;
            let caps: Result<Vec<Value>> = seat.caps.iter().map(|c| rules::cap(c)).collect();
            let caps = caps.map_err(|e| Error::new(format!("seat `{}`: {e}", seat.name)))?;
            if caps.is_empty() {
                return Err(Error::new(format!("seat `{}` has no caps", seat.name)));
            }
            entries.push((
                format!("seat/{}", seat.name),
                fields([
                    (0, key.value()),
                    (1, Value::Array(caps)),
                    (2, Value::Bool(seat.may_share.unwrap_or(false))),
                ]),
            ));
            if seat.root.unwrap_or(true) {
                entries.push((format!("root/{}", seat.name), fields([])));
            }
        }
        if self.commons.is_empty() {
            return Err(Error::new(format!("{FILE} has no [commons.<name>]")));
        }
        for (name, commons) in &self.commons {
            if name == "charter" {
                return Err(Error::new(
                    "`charter` is the charter's own commons; name yours otherwise",
                ));
            }
            entries.push((format!("commons/{name}"), fields([])));
            entries.push((format!("rule/{name}"), rules::parse(&commons.rule)?));
        }
        let charter = self
            .charter
            .as_ref()
            .ok_or_else(|| Error::new(format!("{FILE} has no [charter] rule")))?;
        entries.push(("rule/charter".into(), rules::parse(&charter.rule)?));
        for (name, ob) in &self.obligation {
            let (value, question) = ob.value()?;
            if let Some(q) = question {
                details.push(q);
            }
            entries.push((format!("oblige/{name}"), value));
        }
        Ok((entries, details))
    }
}

impl ObligationT {
    /// Its definition as formats §8 writes it, and its question's text by digest, if it has one.
    pub fn value(&self) -> Result<(Value, One)> {
        let (from, to) = rules::pattern(self.names.as_deref().unwrap_or("*"))?;
        let mut kinds: Vec<Vec<u8>> = self.kinds.iter().map(|k| k.as_bytes().to_vec()).collect();
        kinds.sort();
        kinds.dedup();
        let mut parts = vec![
            (0, Value::Bytes(self.commons.as_bytes().to_vec())),
            (1, Value::Bytes(from)),
            (2, to.map_or(Value::Null, Value::Bytes)),
            (
                3,
                Value::Array(kinds.into_iter().map(Value::Bytes).collect()),
            ),
        ];
        if let Some(by) = &self.by {
            let (f, t) = rules::pattern(by)?;
            if !(f.is_empty() && t.is_none()) {
                parts.push((
                    4,
                    Value::Array(vec![Value::Bytes(f), t.map_or(Value::Null, Value::Bytes)]),
                ));
            }
        }
        if let Some(n) = self.at_least.filter(|n| *n != 1) {
            parts.push((5, Value::Int(n)));
        }
        if let Some(apart) = &self.apart {
            let mut bits = 0;
            for part in apart.split('+') {
                bits |= match part.trim() {
                    "author" => 1,
                    "sponsors" => 2,
                    "subjects" => 4,
                    other => return Err(Error::new(format!("`{other}` isn't one to set apart"))),
                };
            }
            if bits != 0 {
                parts.push((6, Value::Int(bits)));
            }
        }
        let mut question = None;
        if let Some(q) = &self.question {
            let d = Digest::of(QUESTION, q.as_bytes());
            parts.push((10, d.value()));
            question = Some((d, q.as_bytes().to_vec()));
        }
        let value = fields(parts);
        if Obligation::read(value.clone()).is_none() {
            return Err(Error::new(
                "an obligation breaks formats §8: kinds can't be empty, and ranges can't be",
            ));
        }
        Ok((value, question))
    }
}

/// A map with integer keys.
pub fn fields(entries: impl IntoIterator<Item = (i64, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(Value::Int(key), value);
    }
    Value::Map(map)
}

/// A capability, read: actions, commons (none: every), names.
#[derive(Clone, Debug)]
pub struct CapInfo {
    /// The actions.
    pub actions: Range,
    /// The commons, or every one.
    pub commons: Option<Vec<u8>>,
    /// The names.
    pub names: Range,
}

impl CapInfo {
    /// Whether it holds an action on a commons, on some names.
    pub fn holds(&self, action: &str, commons: &str) -> bool {
        self.actions.contains(action.as_bytes())
            && self
                .commons
                .as_ref()
                .is_none_or(|c| c == commons.as_bytes())
    }

    /// Whether it holds an action on one name of a commons.
    pub fn holds_name(&self, action: &str, commons: &str, name: &[u8]) -> bool {
        self.holds(action, commons) && self.names.contains(name)
    }

    /// From a kernel capability.
    pub fn of(cap: &kernel::Cap) -> CapInfo {
        CapInfo {
            actions: cap.actions.clone(),
            commons: cap.commons.clone(),
            names: cap.names.clone(),
        }
    }

    /// In the text form.
    pub fn show(&self) -> String {
        let actions = rules::show(&self.actions);
        let commons = self
            .commons
            .as_ref()
            .map_or_else(|| "*".to_string(), |c| text(c));
        let names = rules::show(&self.names);
        if names == "*" {
            format!("{actions} {commons}")
        } else {
            format!("{actions} {commons} {names}")
        }
    }
}

/// A seat as genesis wrote it.
#[derive(Clone, Debug)]
pub struct SeatInfo {
    /// Its name.
    pub name: String,
    /// Its id.
    pub id: Digest,
    /// Its key.
    pub key: PublicKey,
    /// Its capabilities.
    pub caps: Vec<CapInfo>,
    /// Whether it may share.
    pub may_share: bool,
}

/// What a genesis says, read back.
#[derive(Clone, Debug)]
pub struct Charter {
    /// The seats.
    pub seats: Vec<SeatInfo>,
    /// Rules by commons.
    pub rules: BTreeMap<String, Rule>,
    /// `oblige/<name>`: name, and the definition.
    pub obligations: Vec<(String, Obligation)>,
    /// The commons.
    pub commons: Vec<String>,
    /// The charter's manifest: entry names to digests of their content.
    pub manifest: Manifest,
    /// Seats it no longer has, by id, and their names: so what they signed still reads by name.
    pub former: Vec<(Digest, String)>,
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The order of names in genesis's map: shorter first, then as bytes (formats §1).
fn map_order(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

impl Charter {
    /// What a genesis says, as the kernel reads it: seats, rules, obligations and commons in the order its
    /// map holds their entries.
    pub fn read(genesis: &Genesis) -> Result<Charter> {
        let mut seats: Vec<(Vec<u8>, SeatInfo)> = Vec::new();
        for (name, id) in genesis.seats() {
            let seat = genesis
                .seat(&name)
                .ok_or_else(|| Error::new("genesis can't be read back"))?;
            let info = SeatInfo {
                name: text(&name),
                id,
                key: seat.key,
                caps: seat.caps.iter().map(CapInfo::of).collect(),
                may_share: seat.may_share,
            };
            seats.push(([b"seat/", name.as_slice()].concat(), info));
        }
        seats.sort_by(|(a, _), (b, _)| map_order(a, b));
        let rules = genesis
            .rules()
            .iter()
            .map(|(commons, rule)| (text(commons), rule.clone()))
            .collect();
        let mut obligations: Vec<(&Vec<u8>, &Obligation)> = genesis.obligations().iter().collect();
        obligations.sort_by(|(a, _), (b, _)| map_order(a, b));
        let mut commons: Vec<Vec<u8>> = genesis
            .commons()
            .iter()
            .map(|c| [b"commons/", c.as_slice()].concat())
            .collect();
        commons.sort_by(|a, b| map_order(a, b));
        Ok(Charter {
            seats: seats.into_iter().map(|(_, s)| s).collect(),
            rules,
            obligations: obligations
                .into_iter()
                .map(|(name, o)| {
                    (
                        text(name.strip_prefix(b"oblige/").unwrap_or(name)),
                        o.clone(),
                    )
                })
                .collect(),
            commons: commons
                .iter()
                .map(|c| text(c.strip_prefix(b"commons/").unwrap_or(c)))
                .collect(),
            manifest: genesis.manifest().clone(),
            former: Vec::new(),
        })
    }

    /// The charter in force on a line: genesis's as the charter blocks since have changed it. Seats
    /// set and since replaced or removed are kept in `former`.
    pub fn in_force(
        genesis: &Genesis,
        ledger: &kernel::Ledger,
        view: &kernel::View,
    ) -> Result<Charter> {
        let now = view
            .in_force()
            .ok_or_else(|| Error::new("the charter line can't be read"))?;
        let mut seats: Vec<(Vec<u8>, SeatInfo)> = now
            .seats()
            .into_iter()
            .map(|(name, id, seat)| {
                let info = SeatInfo {
                    name: text(&name),
                    id,
                    key: seat.key,
                    caps: seat.caps.iter().map(CapInfo::of).collect(),
                    may_share: seat.may_share,
                };
                ([b"seat/", name.as_slice()].concat(), info)
            })
            .collect();
        seats.sort_by(|(a, _), (b, _)| map_order(a, b));
        let mut ever: Vec<(Digest, String)> = genesis
            .seats()
            .into_iter()
            .map(|(name, id)| (id, text(&name)))
            .collect();
        for block in view.charter() {
            let Some(kernel::Body::Charter(cb)) = ledger.event(&block).map(|e| &e.body) else {
                continue;
            };
            let Some(kernel::Body::Proposal(p)) =
                cb.proposal.and_then(|p| ledger.event(&p)).map(|e| &e.body)
            else {
                continue;
            };
            for (name, _, to) in &p.change {
                if let (Some(seat), Some(_)) = (name.strip_prefix(b"seat/"), to) {
                    ever.push((kernel::genesis::seat_id(&block, seat), text(seat)));
                }
            }
        }
        let former = ever
            .into_iter()
            .filter(|(id, _)| !seats.iter().any(|(_, s)| s.id == *id))
            .collect();
        let mut obligations: Vec<(&Vec<u8>, &Obligation)> = now.obligations().iter().collect();
        obligations.sort_by(|(a, _), (b, _)| map_order(a, b));
        let mut commons: Vec<Vec<u8>> = now
            .commons()
            .iter()
            .map(|c| [b"commons/", c.as_slice()].concat())
            .collect();
        commons.sort_by(|a, b| map_order(a, b));
        Ok(Charter {
            seats: seats.into_iter().map(|(_, s)| s).collect(),
            rules: now
                .rules()
                .iter()
                .map(|(commons, rule)| (text(commons), rule.clone()))
                .collect(),
            obligations: obligations
                .into_iter()
                .map(|(name, o)| {
                    (
                        text(name.strip_prefix(b"oblige/").unwrap_or(name)),
                        o.clone(),
                    )
                })
                .collect(),
            commons: commons
                .iter()
                .map(|c| text(c.strip_prefix(b"commons/").unwrap_or(c)))
                .collect(),
            manifest: now.manifest().clone(),
            former,
        })
    }

    /// The seats a key holds.
    pub fn seat_by_key(&self, key: &PublicKey) -> Vec<&SeatInfo> {
        self.seats.iter().filter(|s| s.key == *key).collect()
    }

    /// A seat by id.
    pub fn seat(&self, id: &Digest) -> Option<&SeatInfo> {
        self.seats.iter().find(|s| s.id == *id)
    }

    /// A seat's name by id, one it has or a former one.
    pub fn seat_name(&self, id: &Digest) -> Option<&str> {
        self.seat(id).map(|s| s.name.as_str()).or_else(|| {
            self.former
                .iter()
                .find(|(f, _)| f == id)
                .map(|(_, n)| n.as_str())
        })
    }

    /// An obligation's name by id.
    pub fn obligation_name(&self, id: &Digest) -> Option<&str> {
        self.obligations
            .iter()
            .find(|(_, o)| o.id == *id)
            .map(|(n, _)| n.as_str())
    }

    /// An obligation by name.
    pub fn obligation(&self, name: &str) -> Option<&Obligation> {
        self.obligations
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, o)| o)
    }

    /// The charter's root.
    pub fn root(&self) -> Digest {
        self.manifest.root(Root::Full)
    }

    /// Lines describing it.
    pub fn describe(&self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.seats {
            let caps: Vec<String> = s.caps.iter().map(CapInfo::show).collect();
            out.push(format!(
                "seat {} {} [{}]",
                s.name,
                public_text(&s.key),
                caps.join(", ")
            ));
        }
        for (c, r) in &self.rules {
            out.push(format!("rule/{c} = {}", rules::display(r)));
        }
        for (n, o) in &self.obligations {
            let kinds: Vec<String> = o.kinds.iter().map(|k| text(k)).collect();
            out.push(format!(
                "oblige/{n} on {} {}: kinds {}, by {}, at least {}",
                text(&o.region.commons),
                rules::show(&o.region.names),
                kinds.join("|"),
                rules::show(&o.by),
                o.at_least
            ));
        }
        out
    }
}

/// The default constitution for a code repository. `me`: the public key of whoever writes it.
pub fn template(me: Option<&str>, nonce: &str) -> String {
    let me = me.unwrap_or("ed25519:REPLACE-with-the-key-from-ratchet-key-new");
    TEMPLATE.replace("@ME@", me).replace("@NONCE@", nonce)
}

const TEMPLATE: &str = r#"# Ratchet constitution for this repository: a trial (crates/cli/README.md).
#
# `ratchet init` turns the [ledger], [[seat]], [commons.*], [charter] and [obligation.*]
# sections into the ledger's genesis. After that, editing them changes nothing until the
# change is decided: `ratchet charter` shows what an edit would change, `ratchet charter propose`
# proposes it under [charter]'s rule, and `ratchet charter land` carries it out. Every other
# section is read on every run, and so is an obligation's `command`.

[ledger]
# Makes this ledger's id unique. Never reuse it for another ledger.
nonce = "@NONCE@"

# A seat is one voice. `key` is its holder's public key, from `ratchet key new`.
# A capability is "action commons [names]": `rule/*` is every ruling, `*` every commons.
# `refine main` lets a member mark an intent ready and grant an agent the work; `may_share`
# lets them make that grant. `oblige main` lets a member or CI add an obligation to a proposal,
# as binding an intent's frozen checks to the agent's proposals: an obligation can only close.
# `evidence/inspection main` lets a member record what they saw, for a check shown by inspection, and
# `evidence/answer main` answer a blocking review finding (ratchet-review); CI's `evidence/repro main`
# shows one fixed by its reproduction.
[[seat]]
name = "dev/a"
key = "@ME@"
may_share = true
caps = [
  "propose main", "rule/approve main", "rule/veto main", "rule/waive main", "rule/set-aside main", "order main",
  "refine main", "oblige main", "evidence/inspection main", "evidence/answer main",
  "propose charter", "rule/approve charter", "rule/veto charter", "order charter",
]

[[seat]]
name = "dev/b"
key = "ed25519:REPLACE-with-the-second-member-key"
may_share = true
caps = [
  "propose main", "rule/approve main", "rule/veto main", "rule/waive main", "rule/set-aside main", "order main",
  "refine main", "oblige main", "evidence/inspection main", "evidence/answer main",
  "propose charter", "rule/approve charter", "rule/veto charter", "order charter",
]

# The CI seat: it gives the `ci` evidence, binds intents' checks, and reports blocks when the
# branch moves.
# Its key lives only in a GitHub environment limited to the default branch.
[[seat]]
name = "ci"
key = "ed25519:REPLACE-with-the-ci-key"
caps = ["evidence/ci main", "evidence/repro main", "oblige main", "order main"]

# A source seat signs signals, and nothing else. Not a root: it is no voice in any count.
# [[seat]]
# name = "src/feedback"
# key = "ed25519:REPLACE-with-the-source-key"
# root = false
# caps = ["emit/signal *"]

# A commons is something the team changes only by decision. Its domain plugin says what its
# versions are: for `git`, the trees of a branch's commits.
[commons.main]
domain = "git"
branch = "main"
# Every obligation met, one approval from a member other than the author, and no member's veto.
# An agent working under a member's grant is that member's voice, so the grantor is the author too.
rule = "all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]"
# Or let evidence alone land a change, and need an approval only where it touches src/payments/.
# `met` holds with no obligations, so this is only as strong as the standing ones (docs/judging.md §6).
# rule = "all[met, none(veto, dev/*), changes(src/payments/*, count(approve, dev/*, 1, author))]"
# A proposal lands onto a head that moved since it was made where no file it changes moved there, and
# its decision is open on the tree that makes; `fast_forward_only = true` keeps to the block it was based
# on. `check_after_land` runs an obligation's command on that tree once it lands, and records the outcome.
# fast_forward_only = false
# check_after_land = "tests"

[charter]
rule = "all[count(approve, dev/*, 2), none(veto, dev/*)]"

# Evidence of kind `ci`, from the seat named `ci`, that the tests pass on the proposed tree.
# Members hold `rule/waive main`, so the team can get past a broken check; a waiver is marked wherever it counts.
[obligation.tests]
commons = "main"
kinds = ["ci"]
by = "ci"
question = "The test suite passes on the proposed tree"
command = ["cargo", "test"]
# What the command reads. With `narrow/ci main` in CI's caps, its pass names only these, and carries to
# every later tree, a rebase onto a moved main included, where they are unchanged. Leave it out, and a
# pass counts only on the exact tree it ran on.
# reads = ["src/*", "Cargo.toml", "Cargo.lock"]

[sync]
remote = "origin"

# Plugins: "" finds ratchet-<name> on the PATH; a string is a path; a list is a command.
# Every plugin listed here receives the hooks it asks for.
[plugins]
git = ""
# github = ""
# linear = ""
# flow = ""
# review = ""
# work = ""
# mux = ""
# feedback = ["python", "plugins/ratchet_feedback.py"]

[git]
issue_prefixes = []   # issue key prefixes to find in branches and commits, as ["ENG"]

[github]
# repo = "owner/name"          # default: GITHUB_REPOSITORY, then the remote's URL
# environment = "ratchet-ci"   # the GitHub environment holding the CI key, limited to the default branch

[flow]
# agent_names = "*"            # what an agent's grant may change, by default
# agent_events = 20            # how many events it may sign
# check_text = true            # keep each frozen check's first 140 characters beside its digest
# [flow.methods.test]          # what a check shown by test becomes; the default is CI's `ci` evidence
# kinds = ["ci"]
# by = "ci"
# [flow.methods.inspection]    # and by inspection: a member's, not the author's
# kinds = ["inspection"]
# by = "dev/*"
# apart = "author"

[review]
# repro = false                # let CI clear a finding by its reproduction; a member's answer always can
# repro_programs = ["cargo"]   # what `finding repro` may run of a reviewer's reproduction
# scoped_max = 20              # a round whose delta is larger than this many files is full
# drift_budget = 60            # and so is one past this many files since the last full round
# recurring_min = 3            # `finding recurring`: a category with this many findings, on two or more lines of work

[work]
# actions = ["review", "respond", "implement"]   # what a machine takes; RATCHET_WORK_ACTIONS overrides
# lease = 3600                                   # seconds a claim lives without an outcome
# [work.run]                                     # the command for each, with {proposal}, {size}, {issue}, ...
# review = ["my-session-runner", "review", "{proposal}", "--size", "{size}"]
# or, in a tmux, Rex or Herdr session a person can attach to (ratchet-mux):
# review = ["ratchet", "mux", "run", "--label", "review-{short}", "--", "my-agent", "review", "{proposal}"]
# [mux]
# backend = "tmux"             # or "rex", "herdr"; unset, the multiplexer ratchet runs inside, else tmux
# keep_failed = true           # keep a failed run's session open for a person to look at

[linear]
# landed_state = "Done"        # move a linked issue here when its proposal lands
# [linear.signals]             # open or link an issue for matching signals; off by default
# open = true
# team_id = "<Linear team id>"
# tags = ["bug"]
# min_severity = "medium"

# [source.feedback]
# seat = "src/feedback"
# key_env = "RATCHET_SOURCE_FEEDBACK_KEY"
# kinds = ["signal"]
"#;

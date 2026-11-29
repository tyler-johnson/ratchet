//! `ratchet.toml`: a small constitution, turned into a genesis (formats §9), and the settings the CLI
//! reads on every run. And the other way: what a genesis says, read back from its bytes.

use crate::keys::{self, public_text};
use crate::{Error, Result, hex, rules};
use kernel::cbor::{self, Map, Value};
use kernel::id::{Digest, ENTRY};
use kernel::{Genesis, Manifest, Obligation, PublicKey, Root, Rule};
use serde::Deserialize;
use std::collections::BTreeMap;

pub(crate) const FILE: &str = "ratchet.toml";
/// The purpose of an obligation's question, by digest.
pub(crate) const QUESTION: &str = "application/vnd.ratchet.question.v1+text";

/// Content kept by digest: `(digest, bytes)`.
pub(crate) type Kept = Vec<(Digest, Vec<u8>)>;
/// One piece of it.
type One = Option<(Digest, Vec<u8>)>;

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Toml {
    pub(crate) ledger: Option<LedgerT>,
    #[serde(default)]
    pub(crate) seat: Vec<SeatT>,
    #[serde(default)]
    pub(crate) commons: BTreeMap<String, CommonsT>,
    pub(crate) charter: Option<CharterT>,
    #[serde(default)]
    pub(crate) obligation: BTreeMap<String, ObligationT>,
    #[serde(default)]
    pub(crate) sync: SyncT,
    #[serde(default)]
    pub(crate) github: GithubT,
    #[serde(default)]
    pub(crate) linear: LinearT,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct LedgerT {
    pub(crate) nonce: Option<String>,
    pub(crate) kernel: Option<Vec<i64>>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct SeatT {
    pub(crate) name: String,
    pub(crate) key: String,
    pub(crate) caps: Vec<String>,
    pub(crate) root: Option<bool>,
    pub(crate) may_share: Option<bool>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct CommonsT {
    pub(crate) branch: Option<String>,
    pub(crate) rule: String,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct CharterT {
    pub(crate) rule: String,
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub(crate) enum Command {
    Line(String),
    Argv(Vec<String>),
}

impl Command {
    pub(crate) fn argv(&self) -> Vec<String> {
        match self {
            Command::Line(line) => line.split_whitespace().map(str::to_string).collect(),
            Command::Argv(argv) => argv.clone(),
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct ObligationT {
    pub(crate) commons: String,
    pub(crate) names: Option<String>,
    pub(crate) kinds: Vec<String>,
    pub(crate) by: Option<String>,
    pub(crate) at_least: Option<i64>,
    pub(crate) apart: Option<String>,
    pub(crate) question: Option<String>,
    /// What CI runs for it. Not in genesis.
    pub(crate) command: Option<Command>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct SyncT {
    pub(crate) remote: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct GithubT {
    pub(crate) repo: Option<String>,
    pub(crate) context: Option<String>,
    /// The GitHub environment that holds the CI key, limited to the default branch.
    pub(crate) environment: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct LinearT {
    #[serde(default)]
    pub(crate) teams: Vec<String>,
    pub(crate) landed_state: Option<String>,
}

impl Toml {
    pub(crate) fn parse(text: &str) -> Result<Toml> {
        toml::from_str(text).map_err(|e| Error::new(format!("{FILE}: {e}")))
    }

    pub(crate) fn remote(&self) -> String {
        self.sync.remote.clone().unwrap_or_else(|| "origin".into())
    }

    /// The git branch a commons follows.
    pub(crate) fn branch(&self, commons: &str) -> String {
        self.commons
            .get(commons)
            .and_then(|c| c.branch.clone())
            .unwrap_or_else(|| commons.to_string())
    }

    /// The commons a command is about when none is named: the only one, or `main`.
    pub(crate) fn default_commons(&self) -> String {
        if self.commons.len() == 1
            && let Some(name) = self.commons.keys().next()
        {
            return name.clone();
        }
        "main".into()
    }

    /// The genesis this file describes, with the question texts to keep by digest.
    pub(crate) fn genesis(&self) -> Result<(Vec<u8>, Kept)> {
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
}

impl ObligationT {
    fn value(&self) -> Result<(Value, One)> {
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

pub(crate) fn fields(entries: impl IntoIterator<Item = (i64, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(Value::Int(key), value);
    }
    Value::Map(map)
}

/// A seat as genesis wrote it.
#[derive(Clone, Debug)]
pub(crate) struct SeatInfo {
    pub(crate) name: String,
    pub(crate) id: Digest,
    pub(crate) key: PublicKey,
    pub(crate) caps: Vec<String>,
}

/// What a genesis says, read back for display and for choosing what to sign.
#[derive(Clone, Debug)]
pub(crate) struct Charter {
    pub(crate) seats: Vec<SeatInfo>,
    pub(crate) rules: BTreeMap<String, Rule>,
    /// `oblige/<name>`: name, and the definition.
    pub(crate) obligations: Vec<(String, Obligation)>,
    pub(crate) commons: Vec<String>,
    /// The charter's manifest: entry names to digests of their content.
    pub(crate) manifest: Manifest,
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

impl Charter {
    pub(crate) fn read(genesis: &Genesis) -> Result<Charter> {
        let bad = || Error::new("genesis can't be read back");
        let Value::Map(mut map) = cbor::decode(genesis.bytes()).map_err(|_| bad())? else {
            return Err(bad());
        };
        let Some(Value::Map(entries)) = map.take(3) else {
            return Err(bad());
        };
        let mut seats = Vec::new();
        let mut rules_map = BTreeMap::new();
        let mut obligations = Vec::new();
        let mut commons = Vec::new();
        let mut manifest = Manifest::new();
        let ids: BTreeMap<Vec<u8>, Digest> = genesis.seats().into_iter().collect();
        for (name, content) in entries.into_entries() {
            let (Value::Bytes(name), Value::Bytes(content)) = (name, content) else {
                return Err(bad());
            };
            manifest = manifest.with(&name, Some(Digest::of(ENTRY, &content)));
            let value = cbor::decode(&content).map_err(|_| bad())?;
            if let Some(seat) = name.strip_prefix(b"seat/") {
                let Value::Map(mut m) = value else {
                    return Err(bad());
                };
                let key = match m.take(0) {
                    Some(Value::Array(parts)) => match parts.as_slice() {
                        [Value::Int(alg), Value::Bytes(public)] => {
                            PublicKey::from_parts(*alg, public)
                        }
                        _ => None,
                    },
                    _ => None,
                }
                .ok_or_else(bad)?;
                let caps = match m.take(1) {
                    Some(Value::Array(caps)) => caps.iter().map(show_cap).collect(),
                    _ => Vec::new(),
                };
                let id = *ids.get(seat).ok_or_else(bad)?;
                seats.push(SeatInfo {
                    name: text(seat),
                    id,
                    key,
                    caps,
                });
            } else if let Some(c) = name.strip_prefix(b"rule/") {
                if let Some(rule) = Rule::read(value) {
                    rules_map.insert(text(c), rule);
                }
            } else if let Some(o) = name.strip_prefix(b"oblige/") {
                if let Some(ob) = Obligation::read(value) {
                    obligations.push((text(o), ob));
                }
            } else if let Some(c) = name.strip_prefix(b"commons/") {
                commons.push(text(c));
            }
        }
        Ok(Charter {
            seats,
            rules: rules_map,
            obligations,
            commons,
            manifest,
        })
    }

    pub(crate) fn seat_by_key(&self, key: &PublicKey) -> Vec<&SeatInfo> {
        self.seats.iter().filter(|s| s.key == *key).collect()
    }

    pub(crate) fn seat_name(&self, id: &Digest) -> Option<&str> {
        self.seats
            .iter()
            .find(|s| s.id == *id)
            .map(|s| s.name.as_str())
    }

    pub(crate) fn obligation_name(&self, id: &Digest) -> Option<&str> {
        self.obligations
            .iter()
            .find(|(_, o)| o.id == *id)
            .map(|(n, _)| n.as_str())
    }

    pub(crate) fn obligation(&self, name: &str) -> Option<&Obligation> {
        self.obligations
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, o)| o)
    }

    pub(crate) fn root(&self) -> Digest {
        self.manifest.root(Root::Full)
    }

    pub(crate) fn describe(&self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.seats {
            out.push(format!(
                "seat {} {} [{}]",
                s.name,
                public_text(&s.key),
                s.caps.join(", ")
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

fn show_cap(cap: &Value) -> String {
    let Value::Array(parts) = cap else {
        return "?".into();
    };
    let b = |v: Option<&Value>| match v {
        Some(Value::Bytes(b)) => Some(b.clone()),
        _ => None,
    };
    let actions = rules::show_range(
        &b(parts.first()).unwrap_or_default(),
        b(parts.get(1)).as_deref(),
    );
    let commons = b(parts.get(2)).map_or_else(|| "*".to_string(), |c| text(&c));
    let names = rules::show_range(
        &b(parts.get(3)).unwrap_or_default(),
        b(parts.get(4)).as_deref(),
    );
    if names == "*" {
        format!("{actions} {commons}")
    } else {
        format!("{actions} {commons} {names}")
    }
}

/// The default constitution for a code repository. `me`: the public key of whoever writes it.
pub(crate) fn template(me: Option<&str>, nonce: &str) -> String {
    let me = me.unwrap_or("ed25519:REPLACE-with-the-key-from-ratchet-key-new");
    format!(
        r#"# Ratchet constitution for this repository: a trial (crates/cli/README.md).
#
# `ratchet init` turns the [ledger], [[seat]], [commons.*], [charter] and [obligation.*]
# sections into the ledger's genesis. After that, editing them changes nothing: this trial
# can't amend a charter yet. [sync], [github] and [linear] are read on every run, and so is an
# obligation's `command`.

[ledger]
# Makes this ledger's id unique. Never reuse it for another ledger.
nonce = "{nonce}"

# A seat is one voice. `key` is its holder's public key, from `ratchet key new`.
# A capability is "action commons [names]": `rule/*` is every ruling, `*` every commons.
[[seat]]
name = "dev/a"
key = "{me}"
caps = [
  "propose main", "rule/approve main", "rule/veto main", "rule/waive main", "rule/set-aside main", "order main",
  "propose charter", "rule/approve charter", "rule/veto charter", "order charter",
]

[[seat]]
name = "dev/b"
key = "ed25519:REPLACE-with-the-second-member-key"
caps = [
  "propose main", "rule/approve main", "rule/veto main", "rule/waive main", "rule/set-aside main", "order main",
  "propose charter", "rule/approve charter", "rule/veto charter", "order charter",
]

# The CI seat: it gives the `ci` evidence, and reports blocks when the branch moves.
# Its key lives only in the repository secret RATCHET_CI_KEY.
[[seat]]
name = "ci"
key = "ed25519:REPLACE-with-the-ci-key"
caps = ["evidence/ci main", "order main"]

# A commons is a branch the team changes only by decision.
[commons.main]
branch = "main"
# Every obligation met, one approval from a member other than the author, and no member's veto.
rule = "all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]"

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

[sync]
remote = "origin"

[github]
# repo = "owner/name"   # default: GITHUB_REPOSITORY, then the remote's URL
# environment = "ratchet-ci"   # the GitHub environment holding RATCHET_CI_KEY, limited to the default branch

[linear]
teams = []            # issue key prefixes to find in branches, commits and titles, as ["ENG"]
# landed_state = "Done"   # move a linked issue here when its proposal lands
"#
    )
}

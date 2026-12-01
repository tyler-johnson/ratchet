//! Ledgers of many events, made fast: events signed on seats' chains as the client signs them, written
//! to a clone's store in one version through `git fast-import`.

use super::Who;
use client::constitution::fields;
use client::keys::Key;
use client::state::State;
use client::store::{GitRefs, Store};
use kernel::cbor::{self, Value};
use kernel::{Digest, Event};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Seats' chains to sign more events on, each event seeing the last one signed.
pub struct Chains {
    lid: Digest,
    chains: Vec<(Key, Digest, i64, Option<Digest>)>,
    last: Vec<Digest>,
}

impl Chains {
    pub fn of(dir: &Path, signers: &[&Who]) -> Chains {
        let store = GitRefs::open(dir);
        let state = State::load(&store, None).unwrap();
        let chains = signers
            .iter()
            .map(|w| {
                let key = || Key::parse(&w.key_text(), "bench").unwrap();
                let me = client::sign::Me::find(&state, Box::new(key())).unwrap();
                let top = state
                    .events
                    .iter()
                    .filter(|l| l.event.under == me.grant)
                    .max_by_key(|l| l.event.seq);
                let seq = top.map_or(0, |l| l.event.seq as i64 + 1);
                (key(), me.grant, seq, top.map(|l| l.id))
            })
            .collect();
        Chains {
            lid: state.lid(),
            chains,
            last: state.frontier(),
        }
    }

    /// The next event on chain `c`, claiming `time`: its path and its wire bytes.
    pub fn sign(&mut self, c: usize, n: usize, time: i64) -> (String, Vec<u8>) {
        let (key, grant, seq, prev) = &mut self.chains[c];
        let body = client::json::to_cbor(&serde_json::json!({
            "n": n,
            "note": "a note of about the size a finding, a claim or a signal carries on a busy ledger",
        }))
        .unwrap();
        let seen: Vec<Value> = self
            .last
            .iter()
            .filter(|d| Some(**d) != *prev)
            .map(Digest::value)
            .collect();
        let bytes = cbor::encode(&fields([
            (0, self.lid.value()),
            (1, Value::Text("bench.note".into())),
            (2, grant.value()),
            (3, Value::Int(*seq)),
            (4, prev.map_or(Value::Null, |d| d.value())),
            (5, Value::Array(seen)),
            (6, Value::Array(vec![Value::Int(0), body])),
            (7, Value::Int(time)),
        ]));
        let wire = Event::seal(&bytes, &key.sign(&bytes));
        let id = Digest::of(kernel::id::EVENT, &bytes);
        *seq += 1;
        *prev = Some(id);
        self.last = vec![id];
        (client::store::event_path(&id), wire)
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// Adds items to a clone's store in one new version after its local one, through `git fast-import`.
pub fn write_items(dir: &Path, items: &[(String, Vec<u8>)]) -> String {
    let store = GitRefs::open(dir);
    let head = store.local().unwrap().unwrap();
    let mut stream: Vec<u8> = Vec::new();
    for (i, (_, bytes)) in items.iter().enumerate() {
        stream
            .extend_from_slice(format!("blob\nmark :{}\ndata {}\n", i + 1, bytes.len()).as_bytes());
        stream.extend_from_slice(bytes);
        stream.push(b'\n');
    }
    stream.extend_from_slice(
        format!(
            "commit refs/ratchet/events\ncommitter ratchet <ratchet> 0 +0000\ndata 5\nbench\nfrom {head}\n"
        )
        .as_bytes(),
    );
    for (i, (p, _)) in items.iter().enumerate() {
        stream.extend_from_slice(format!("M 100644 :{} {p}\n", i + 1).as_bytes());
    }
    stream.extend_from_slice(b"\n");
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&stream).unwrap();
    assert!(child.wait().unwrap().success());
    store.local().unwrap().unwrap()
}

/// Adds `n` events to a clone's store, in one version: the seats' chains in turn, each event seeing the
/// last, a millisecond apart in claimed time after the newest held, as a busy team's would be. Returns
/// once the clock is past them, so what a command signs next is newer.
pub fn grow(dir: &Path, signers: &[&Who], n: usize) -> String {
    let mut c = Chains::of(dir, signers);
    let held = State::load(&GitRefs::open(dir), None).unwrap();
    let start = held.events.iter().map(|l| l.time).max().unwrap_or(0) + 1;
    let items: Vec<(String, Vec<u8>)> = (0..n)
        .map(|i| c.sign(i % signers.len(), i, start + i as i64))
        .collect();
    let head = write_items(dir, &items);
    while now_ms() <= start + n as i64 {
        std::thread::sleep(Duration::from_millis(20));
    }
    head
}

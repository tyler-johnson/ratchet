//! Writing events to the store, and publishing them to a remote.
//!
//! Published, an event is signed against what the remote holds and pushed with the store's
//! compare-and-swap: if the remote moved, the push is refused, the event is dropped unseen, and it is
//! signed again on top of the union. So a key that signs from several machines at once, as CI's does
//! from parallel runs, never branches its chain: an event at a `seq` reaches the remote only if no
//! other did first.

use crate::sign::{Me, Signer};
use crate::state::State;
use crate::store::{self, Pushed, Store, Update};
use crate::{Error, Result};
use kernel::Digest;

/// Where new events go.
#[derive(Clone, Debug, Default)]
pub struct Target {
    /// A remote to push to; none keeps them in this clone until `sync`.
    pub remote: Option<String>,
    /// What a domain asks to move with the events, atomically.
    pub also: Vec<Update>,
}

const TRIES: usize = 6;

/// Fetches a remote's events and joins them into the local store. Returns the local version.
pub fn pull(store: &dyn Store, remote: &str) -> Result<Option<String>> {
    let theirs = store.fetch(remote)?;
    let ours = store.local()?;
    let joined = store.join(ours.as_deref(), theirs.as_deref())?;
    if let Some(j) = &joined
        && joined != ours
    {
        store.advance(j, ours.as_deref())?;
    }
    Ok(joined)
}

/// Joins a version into the local one, moving it only from where it was read; again if it moved.
fn join_into_local(store: &dyn Store, version: &str) -> Result<()> {
    for _ in 0..TRIES {
        let ours = store.local()?;
        let Some(joined) = store.join(ours.as_deref(), Some(version))? else {
            return Ok(());
        };
        if Some(&joined) == ours.as_ref() || store.advance(&joined, ours.as_deref()).is_ok() {
            return Ok(());
        }
    }
    Err(Error::new(
        "the local store kept moving while keeping a published event",
    ))
}

/// Pulls, then pushes the joined store; on a refused push, pulls and joins again.
pub fn sync(store: &dyn Store, remote: &str) -> Result<Option<String>> {
    let mut last = String::new();
    for _ in 0..TRIES {
        let Some(head) = pull(store, remote)? else {
            return Ok(None);
        };
        match store.push(remote, &head, &[])? {
            Pushed::Done => return Ok(Some(head)),
            Pushed::Rejected(why) => last = why,
        }
    }
    Err(Error::new(format!(
        "{remote} kept moving while syncing; try again. Last refusal: {last}"
    )))
}

/// Refuses events the kernel wouldn't admit on the state they were signed on, before anything is written or
/// pushed: each is offered, in order, to a copy of the state's ledger, as the next load would (P423). So the
/// client never says signed what isn't an event, as an `unshare` whose body is past 64 KiB (formats §3).
fn admissible(state: &State, made: &[(Digest, Vec<u8>)]) -> Result<()> {
    let mut trial = state.ledger.clone();
    for (id, wire) in made {
        if let Err(r) = trial.admit(wire) {
            // Read off the bytes, since an event the kernel refuses may not read as one.
            let kind = kernel::Event::open(wire)
                .and_then(|(body, _)| match kernel::cbor::decode(&body) {
                    Ok(kernel::cbor::Value::Map(mut m)) => match m.take(1) {
                        Some(kernel::cbor::Value::Text(k)) => Some(k),
                        _ => None,
                    },
                    _ => None,
                })
                .unwrap_or_else(|| "event".to_string());
            return Err(Error::new(format!(
                "nothing was signed: the kernel would refuse the {kind} {}, {}, on the ledger it was signed \
                 on, so it would never count; nothing is written or pushed (decisions P423)",
                crate::hex::short(id),
                crate::state::refusal(&r)
            )));
        }
    }
    Ok(())
}

/// Signs what `make` drafts on the store's current state and writes it, pushing it if asked. `make`
/// may run more than once, each time on a newer state; it returns content to keep by digest.
pub fn publish<F>(store: &dyn Store, me: &Me, to: &Target, make: F) -> Result<Vec<Digest>>
where
    F: FnMut(&State, &mut Signer) -> Result<Vec<(Digest, Vec<u8>)>>,
{
    publish_on(
        store,
        me,
        to,
        || State::load(store, None).map(Box::new),
        make,
    )
}

/// [`publish`], with the state of the store's local version from `load`, as a caller that keeps it
/// loaded gives it.
pub fn publish_on<F, L, S>(
    store: &dyn Store,
    me: &Me,
    to: &Target,
    mut load: L,
    mut make: F,
) -> Result<Vec<Digest>>
where
    F: FnMut(&State, &mut Signer) -> Result<Vec<(Digest, Vec<u8>)>>,
    L: FnMut() -> Result<S>,
    S: std::ops::Deref<Target = State>,
{
    for _ in 0..TRIES {
        if let Some(remote) = &to.remote {
            pull(store, remote)?;
        }
        let loaded = load()?;
        let state: &State = &loaded;
        let mut signer = Signer::new(state, me)?;
        let details = make(state, &mut signer)?;
        if signer.made.is_empty() {
            return Ok(Vec::new());
        }
        admissible(state, &signer.made)?;
        let mut listing = state.listing.clone();
        for (id, wire) in &signer.made {
            store::add(store, &mut listing, store::event_path(id), wire)?;
        }
        for (d, bytes) in &details {
            store::add(store, &mut listing, store::detail_path(d), bytes)?;
        }
        let kinds: Vec<String> = signer
            .made
            .iter()
            .filter_map(|(id, wire)| {
                let (body, _) = kernel::Event::open(wire)?;
                let e = kernel::Event::read(&body)?;
                Some(format!("{} {}", e.kind, crate::hex::short(id)))
            })
            .collect();
        let message = format!("ratchet: {} by {}", kinds.join(", "), me.seat);
        let parents: Vec<String> = state.head.iter().cloned().collect();
        let new = store.commit(&listing, &parents, &message)?;
        let ids: Vec<Digest> = signer.made.iter().map(|(id, _)| *id).collect();
        match &to.remote {
            None => {
                store.advance(&new, state.head.as_deref())?;
                return Ok(ids);
            }
            Some(remote) => match store.push(remote, &new, &to.also)? {
                Pushed::Done => {
                    // The event is on the remote now. If something moved the local version meanwhile, as
                    // a daemon keeping peers' events does, join into it rather than fail.
                    if store.advance(&new, state.head.as_deref()).is_err() {
                        join_into_local(store, &new)?;
                    }
                    return Ok(ids);
                }
                // Never seen by anyone: dropped, and signed again on what the remote has now.
                Pushed::Rejected(_) => continue,
            },
        }
    }
    Err(Error::new(
        "the remote kept moving; nothing was published. Try again",
    ))
}

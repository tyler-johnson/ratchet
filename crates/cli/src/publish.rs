//! Writing events to the store, and publishing them to the remote.
//!
//! Published, an event is signed against what the remote holds and pushed with git's compare-and-swap:
//! if the remote moved, the push is refused, the event is dropped unseen, and it is signed again on top
//! of the union. So keys that sign from several machines at once, as CI's does from parallel runs,
//! never branch their chain: an event at a `seq` reaches the remote only if no other did first.

use crate::constitution::Toml;
use crate::git::Git;
use crate::sign::{Me, Signer};
use crate::state::State;
use crate::store::{self, Pushed};
use crate::{Error, Result};
use kernel::Digest;

/// Where new events go.
#[derive(Clone, Debug, Default)]
pub(crate) struct Target {
    /// A remote to push to, atomically with `branch`; none keeps them in this clone until `sync`.
    pub(crate) remote: Option<String>,
    /// A branch to move with the events: `(branch, commit)`.
    pub(crate) branch: Option<(String, String)>,
}

const TRIES: usize = 6;

/// Fetches a remote's events and joins them into the local store. Returns the local head.
pub(crate) fn pull(git: &Git, remote: &str) -> Result<Option<String>> {
    let theirs = store::fetch(git, remote)?;
    let ours = store::head(git)?;
    let joined = store::merge(git, ours.as_deref(), theirs.as_deref())?;
    if let Some(j) = &joined
        && joined != ours
    {
        git.update_ref(store::REF, j, ours.as_deref())?;
    }
    Ok(joined)
}

/// Pulls, then pushes the joined store; on a refused push, pulls and joins again.
pub(crate) fn sync(git: &Git, remote: &str) -> Result<Option<String>> {
    let mut last = String::new();
    for _ in 0..TRIES {
        let Some(head) = pull(git, remote)? else {
            return Ok(None);
        };
        let spec = format!("{head}:{}", store::REF);
        match store::push(git, remote, &[spec])? {
            Pushed::Done => return Ok(Some(head)),
            Pushed::Rejected(why) => last = why,
        }
    }
    Err(Error::new(format!(
        "{remote} kept moving while syncing; try again. Last refusal: {last}"
    )))
}

/// Signs what `make` drafts on the store's current state and writes it, pushing it if asked. `make`
/// may run more than once, each time on a newer state; it returns content to keep by digest.
pub(crate) fn publish<F>(
    git: &Git,
    toml: &Toml,
    me: &Me,
    to: &Target,
    mut make: F,
) -> Result<Vec<Digest>>
where
    F: FnMut(&State, &mut Signer) -> Result<Vec<(Digest, Vec<u8>)>>,
{
    for _ in 0..TRIES {
        if let Some(remote) = &to.remote {
            pull(git, remote)?;
        }
        let state = State::load(git, toml, None)?;
        let mut signer = Signer::new(&state, me)?;
        let details = make(&state, &mut signer)?;
        if signer.made.is_empty() {
            return Ok(Vec::new());
        }
        let mut listing = state.listing.clone();
        for (id, wire) in &signer.made {
            store::add(git, &mut listing, store::event_path(id), wire)?;
        }
        for (d, bytes) in &details {
            store::add(git, &mut listing, store::detail_path(d), bytes)?;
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
        let new = store::commit(git, &listing, &parents, &message)?;
        let ids: Vec<Digest> = signer.made.iter().map(|(id, _)| *id).collect();
        match &to.remote {
            None => {
                git.update_ref(store::REF, &new, state.head.as_deref())?;
                return Ok(ids);
            }
            Some(remote) => {
                let mut specs = vec![format!("{new}:{}", store::REF)];
                if let Some((branch, commit)) = &to.branch {
                    specs.push(format!("{commit}:refs/heads/{branch}"));
                }
                match store::push(git, remote, &specs)? {
                    Pushed::Done => {
                        git.update_ref(store::REF, &new, state.head.as_deref())?;
                        return Ok(ids);
                    }
                    // Never seen by anyone: dropped, and signed again on what the remote has now.
                    Pushed::Rejected(_) => continue,
                }
            }
        }
    }
    Err(Error::new(
        "the remote kept moving; nothing was published. Try again",
    ))
}

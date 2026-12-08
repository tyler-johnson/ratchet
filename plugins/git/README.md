# `ratchet-git`

The software domain, as a plugin ([plugins](../../docs/plugins.md)): a commons is a git branch, and a revision a
commit. Roles: `domain`. Not normative.

```toml
[plugins]
git = ""                      # ratchet-git on the PATH

[commons.main]
domain = "git"
branch = "main"

[git]
issue_prefixes = ["ENG"]      # keys to find in branch names and commit messages
```

## Manifests

A commit's tree is a manifest: each name is a file's path as git stores it, and each value is

```
H(PAE("application/vnd.ratchet.git-file.v1", mode || 0x00 || content))
```

SHA-256 over the file's git mode in ASCII octal, a zero byte and the blob's bytes; a symlink's content is its target,
a submodule's its commit id in ASCII hex. Content is hashed again rather than reusing git's SHA-1 object ids, and the
mode is in it because an executable bit changes what a file does. Digests are cached in `.git/ratchet/digests`.

## Domain methods

`head` (the branch's commit), `manifest` (a commit's tree; it fetches a commit it lacks from the remote),
`before-propose` (proposes on the newest block a commit descends from, so a branch needn't be rebased first, and refuses one that descends from none; finds the branch and issue keys),
`checkout` and `release` (a temporary worktree), `prepare-landing` (the branch must fast-forward on the remote; the
store pushes it with the block), `apply-landing` (fast-forwards the local branch), `blob` and `file`.

## Landing onto a moved head

When the core lands a proposal onto a head that moved since its base, `prepare-landing` gets `onto` (the head's
commit) and `names` (the paths the proposal's change sets, in hex) beside `revision`, and makes the landing commit:

- its tree is `onto`'s, with each of those paths as `revision` has it, or removed where `revision` has none, built in
  a temporary index (`read-tree`, `update-index --index-info`, `write-tree`), so nothing else in the tree changes;
- its parents are `onto`, first, and `revision`, so the branch moves forward from the head and the proposal's commits
  stay in its history (`git log --first-parent` shows one commit per landing);
- its author is `revision`'s, its message `revision`'s subject and a line naming the head and the proposal.

It answers `{ "revision": <the landing commit>, "updates": [refs/heads/<branch> to it] }`. The core takes the commit
only if its manifest's root is the head's with exactly the proposal's change, so a tree git can't hold (a file where
the head has a directory) is refused, not landed. With `"local": true` it makes the commit and moves nothing.

```toml
[commons.main]
domain = "git"
branch = "main"
fast_forward_only = false     # true: land only onto the block a proposal was based on
check_after_land = "tests"    # optional: an obligation whose command runs on such a landing's tree
```

## `ratchet git install-hooks [--force]`

Writes `.git/hooks/pre-push`: for each branch pushed it runs `ratchet propose <sha>`, then `ratchet sync`. It never
blocks a push: whatever fails goes to `.git/ratchet/hook.log`. Installing twice changes nothing, and another hook is
left alone unless `--force`.

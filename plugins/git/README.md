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
`before-propose` (refuses a commit that doesn't descend from the head's; finds the branch and issue keys),
`checkout` and `release` (a temporary worktree), `prepare-landing` (the branch must fast-forward on the remote; the
store pushes it with the block), `apply-landing` (fast-forwards the local branch), `blob` and `file`.

## `ratchet git install-hooks [--force]`

Writes `.git/hooks/pre-push`: for each branch pushed it runs `ratchet propose <sha>`, then `ratchet sync`. It never
blocks a push: whatever fails goes to `.git/ratchet/hook.log`. Installing twice changes nothing, and another hook is
left alone unless `--force`.

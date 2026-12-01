//! A role's worktree. A reader's is a detached checkout of the revision it reads. An author's is a
//! private branch, named by `[session.role.<role>] branch` (`ratchet/{machine}/{item}`), set to push
//! to its own remote ref (`remote`, `push_ref`: `origin`, `refs/heads/{branch}`), so it never collides
//! with the branch a person has checked out. Worktrees go under `[session] worktrees`, else
//! `<git common dir>/ratchet/session/worktrees/<session>`.
//!
//! A worktree is removed only when nothing would be lost: no change in it, and for a branch that
//! pushes, nothing on it that the remote ref doesn't hold. Otherwise the session is held.

use crate::config::{Role, Tree};
use crate::values::{Values, render};
use crate::{git, repo, state_dir};
use client::plugin::Plugin;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};

fn root_dir(p: &Plugin, cfg: &crate::config::Config) -> Result<PathBuf> {
    let base = repo(p)?;
    Ok(match cfg.str_opt("worktrees") {
        Some(w) if Path::new(&w).is_absolute() => PathBuf::from(w),
        Some(w) => base.join(w),
        None => state_dir(p)?.join("worktrees"),
    })
}

fn resolves(p: &Plugin, dir: &Path, rev: &str) -> Option<String> {
    if rev.is_empty() || rev.starts_with('-') {
        return None;
    }
    git(
        p,
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ],
    )
    .ok()
    .filter(|c| !c.is_empty())
}

/// The commons' branch, from the ledger's settings, for a base when a role names none.
pub fn commons_branch(p: &mut Plugin) -> String {
    let ledger = p.ask("ledger", json!({})).unwrap_or(Json::Null);
    let commons = p.field("commons").unwrap_or("main").to_string();
    crate::s(&ledger, &format!("/settings/{commons}/branch")).to_string()
}

/// Makes the worktree a role works in, and fills in its values. `None` for a role that works in the
/// repository.
pub fn make(
    p: &mut Plugin,
    cfg: &crate::config::Config,
    role: &Role,
    id: &str,
    values: &mut Values,
) -> Result<Option<Json>> {
    let tree = role.tree()?;
    let root = repo(p)?;
    values.insert("repo".into(), root.to_string_lossy().into_owned());
    if tree == Tree::None {
        values.insert("worktree".into(), root.to_string_lossy().into_owned());
        return Ok(None);
    }
    let path = root_dir(p, cfg)?.join(id);
    if path.exists() {
        return Err(Error::new(format!("{} is there already", path.display())));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let ps = path.to_string_lossy().into_owned();
    let remote = render(&role.text("remote", "origin"), values);
    values.insert("remote".into(), remote.clone());
    let cb = commons_branch(p);
    values.insert("commons_branch".into(), cb.clone());
    // The revision read, or the base a branch starts from: the role's, else the item's, else the
    // commons' branch as the remote has it, else HEAD.
    let wanted = render(
        &role.text(
            if tree == Tree::Detached {
                "revision"
            } else {
                "base"
            },
            "{revision}",
        ),
        values,
    );
    let candidates = [
        wanted,
        format!("{remote}/{cb}"),
        cb.clone(),
        "HEAD".to_string(),
    ];
    let base = candidates
        .iter()
        .find_map(|c| resolves(p, &root, c).map(|commit| (c.clone(), commit)))
        .ok_or_else(|| Error::new("no revision to start the worktree from"))?;
    values.insert("base".into(), base.1.clone());
    match tree {
        Tree::Detached => {
            git(p, &root, &["worktree", "add", "--detach", &ps, &base.1])?;
            values.insert("worktree".into(), ps.clone());
            values.insert("branch".into(), String::new());
            Ok(Some(json!({
                "path": ps, "mode": "detached", "base": base.1,
            })))
        }
        Tree::Branch => {
            let branch = render(&role.text("branch", "ratchet/{machine}/{item}"), values);
            git(p, &root, &["check-ref-format", "--branch", &branch])
                .map_err(|_| Error::new(format!("`{branch}` isn't a branch name git takes")))?;
            values.insert("branch".into(), branch.clone());
            let push_ref = render(&role.text("push_ref", "refs/heads/{branch}"), values);
            values.insert("push_ref".into(), push_ref.clone());
            let exists = resolves(p, &root, &format!("refs/heads/{branch}")).is_some();
            if exists {
                git(p, &root, &["worktree", "add", &ps, &branch])?;
            } else {
                git(p, &root, &["worktree", "add", "-b", &branch, &ps, &base.1])?;
            }
            // A plain `git push` from the worktree goes to the session's own ref, never another.
            let wt = Path::new(&ps);
            git(
                p,
                wt,
                &["config", &format!("branch.{branch}.remote"), &remote],
            )?;
            git(
                p,
                wt,
                &["config", &format!("branch.{branch}.merge"), &push_ref],
            )?;
            git(
                p,
                wt,
                &["config", &format!("branch.{branch}.pushRemote"), &remote],
            )?;
            values.insert("worktree".into(), ps.clone());
            values.insert("push".into(), format!("git push {remote} HEAD:{push_ref}"));
            Ok(Some(json!({
                "path": ps, "mode": "branch", "branch": branch, "base": base.1,
                "remote": remote, "push_ref": push_ref, "push": role.pushes(),
            })))
        }
        Tree::None => Ok(None),
    }
}

/// What the remote holds at a worktree's push ref, if anything.
pub fn pushed(p: &Plugin, wt: &Json) -> Result<Option<String>> {
    let dir = PathBuf::from(crate::s(wt, "/path"));
    let out = git(
        p,
        &dir,
        &[
            "ls-remote",
            crate::s(wt, "/remote"),
            crate::s(wt, "/push_ref"),
        ],
    )?;
    Ok(out
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().next())
        .map(str::to_string))
}

/// The worktree's HEAD.
pub fn head(p: &Plugin, wt: &Json) -> Result<String> {
    git(p, Path::new(crate::s(wt, "/path")), &["rev-parse", "HEAD"])
}

/// Changes in it, as `git status --porcelain` lists them.
pub fn changes(p: &Plugin, wt: &Json) -> Result<Vec<String>> {
    let out = git(
        p,
        Path::new(crate::s(wt, "/path")),
        &["status", "--porcelain", "--untracked-files=normal"],
    )?;
    Ok(out.lines().map(str::to_string).collect())
}

/// How many commits on a pushing branch the remote ref doesn't hold.
pub fn unpushed(p: &Plugin, wt: &Json) -> Result<usize> {
    if wt.get("push").and_then(Json::as_bool) != Some(true) {
        return Ok(0);
    }
    let dir = PathBuf::from(crate::s(wt, "/path"));
    let mut not = vec![crate::s(wt, "/base").to_string()];
    if let Some(sha) = pushed(p, wt)? {
        if resolves(p, &dir, &sha).is_none() {
            let _ = git(
                p,
                &dir,
                &[
                    "fetch",
                    "--quiet",
                    crate::s(wt, "/remote"),
                    crate::s(wt, "/push_ref"),
                ],
            );
        }
        if resolves(p, &dir, &sha).is_some() {
            not.push(sha);
        }
    }
    let mut args = vec![
        "rev-list".to_string(),
        "--count".into(),
        "HEAD".into(),
        "--not".into(),
    ];
    args.extend(not);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    Ok(git(p, &dir, &refs)?.parse().unwrap_or(0))
}

/// Why a worktree can't be removed without losing work, if it can't.
pub fn would_lose(p: &Plugin, wt: &Json) -> Result<Option<String>> {
    let changed = changes(p, wt)?;
    if !changed.is_empty() {
        return Ok(Some(format!(
            "the worktree has {} uncommitted change(s)",
            changed.len()
        )));
    }
    let n = unpushed(p, wt)?;
    if n > 0 {
        return Ok(Some(format!(
            "{} has {n} commit(s) {} {} doesn't hold",
            crate::s(wt, "/branch"),
            crate::s(wt, "/remote"),
            crate::s(wt, "/push_ref")
        )));
    }
    Ok(None)
}

/// Removes a worktree, and its private branch once the remote holds it. `force` removes one with
/// changes, and deletes the branch whatever it holds.
pub fn remove(p: &Plugin, wt: &Json, force: bool) -> Result<()> {
    let root = repo(p)?;
    let path = crate::s(wt, "/path").to_string();
    if Path::new(&path).exists() {
        let mut args = vec!["worktree", "remove"];
        if force {
            args.push("--force");
        }
        args.push(&path);
        git(p, &root, &args)?;
    }
    // A branch that pushes is on the remote; one that doesn't is the work itself, and stays.
    let branch = crate::s(wt, "/branch");
    let pushes = wt.get("push").and_then(Json::as_bool) == Some(true);
    if !branch.is_empty() && crate::s(wt, "/mode") == "branch" && (pushes || force) {
        let _ = git(p, &root, &["branch", "-D", branch]);
    }
    Ok(())
}

#!/usr/bin/env python3
"""Keeps this repository's cargo target directories from growing without end. Cargo never deletes old
artifacts: every version of a dependency, every toolchain and every feature set it ever built stays. This
removes a target directory whole, by `cargo clean`, which waits for any build holding it, when

  - the toolchain that built it is not the one rust-toolchain.toml pins: after an upgrade nothing in it is
    used again; or
  - it holds more than --max-gb (10 by default, or RATCHET_TARGET_MAX_GB).

It looks at the target directory of every worktree `git worktree list` names (the main checkout, agents'
worktrees under .claude/worktrees) and at scripts/equiv.sh's cache. A build after a removal takes the
dependencies back from sccache where RUSTC_WRAPPER is sccache, so it costs mostly the workspace's own crates
and the links.

  python scripts/trim-targets.py [--max-gb N] [--dry-run | --hook]

Claude Code runs it with --hook as each session starts (.claude/settings.json): the check takes a fraction of
a second, and any removal goes on in a process of its own, so no session waits for a build another holds. It
logs to ~/.cache/ratchet/trim-targets.log.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import traceback
from pathlib import Path

MARK = ".ratchet-toolchain"  # the toolchain this directory was last checked under


def pinned(tree: Path):
    """The toolchain rust-toolchain.toml pins, if it pins a version rather than a channel like stable."""
    try:
        m = re.search(r'^\s*channel\s*=\s*"([^"]+)"', (tree / "rust-toolchain.toml").read_text(), re.M)
    except OSError:
        return None
    return m.group(1) if m and re.fullmatch(r"\d+\.\d+(\.\d+)?", m.group(1)) else None


def built_with(target: Path):
    """The toolchain that last built in target: its mark, or failing that the rustc that cargo recorded."""
    try:
        return (target / MARK).read_text().strip() or None
    except OSError:
        pass
    try:
        info = json.loads((target / ".rustc_info.json").read_text())
    except (OSError, ValueError):
        return None
    for out in info.get("outputs", {}).values():
        m = re.search(r"^release: (\S+)$", out.get("stdout", ""), re.M)
        if m:
            return m.group(1)
    return None


def size(path: Path) -> int:
    total, stack = 0, [path]
    while stack:
        try:
            entries = os.scandir(stack.pop())
        except OSError:
            continue
        with entries:
            for e in entries:
                try:
                    if e.is_dir(follow_symlinks=False):
                        stack.append(e.path)
                    else:
                        total += e.stat(follow_symlinks=False).st_size
                except OSError:
                    pass
    return total


def worktrees(repo: Path):
    out = subprocess.run(["git", "-C", str(repo), "worktree", "list", "--porcelain"],
                         capture_output=True, text=True, check=True).stdout
    return [Path(line[len("worktree "):]) for line in out.splitlines() if line.startswith("worktree ")]


def cache_dir() -> Path:
    return Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "ratchet"


def plan(repo: Path, max_gb: float):
    """Each target directory there is: (tree whose manifest applies, the directory, its size in GB, why it goes
    or None, the toolchain to mark it with if it stays)."""
    dirs = [(tree, tree / "target", True) for tree in worktrees(repo)]
    equiv = Path(os.environ.get("EQUIV_CACHE") or cache_dir() / "equiv")
    # equiv.sh builds two trees there, each under its own toolchain: only the size applies.
    dirs.append((repo, Path(os.environ.get("EQUIV_TARGET") or equiv / "target"), False))
    out = []
    for tree, target, by_toolchain in dirs:
        if not target.is_dir():
            continue
        want = pinned(tree) if by_toolchain else None
        have = built_with(target) if want else None
        gb = size(target) / 2**30
        why = None
        if want and have and have != want:
            why = f"built by Rust {have}, and {want} is pinned"
        elif gb > max_gb:
            why = f"over {max_gb:g} GB"
        out.append((tree, target, gb, why, want))
    return out


def cargo() -> str:
    """cargo on the PATH, or rustup's: a hook started from an app on macOS may have a PATH without it."""
    home = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo") / "bin"
    return shutil.which("cargo") or shutil.which("cargo", path=str(home)) or "cargo"


def remove(tree: Path, target: Path) -> bool:
    # cargo clean waits for a build holding the directory, and refuses one without cargo's CACHEDIR.TAG.
    r = subprocess.run([cargo(), "clean", "--quiet", "--manifest-path", str(tree / "Cargo.toml"),
                        "--target-dir", str(target)], cwd=tree)
    if r.returncode != 0:
        print(f"  cargo clean failed (exit {r.returncode})", file=sys.stderr)
    return r.returncode == 0


def detach(args):
    """Runs this script again with args in a process of its own that outlives the hook, logging to a file."""
    log = cache_dir() / "trim-targets.log"
    log.parent.mkdir(parents=True, exist_ok=True)
    kw = {}
    if os.name == "nt":
        kw["creationflags"] = (subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP
                               | subprocess.CREATE_NO_WINDOW | subprocess.BELOW_NORMAL_PRIORITY_CLASS)
    else:
        kw["start_new_session"] = True
        kw["preexec_fn"] = lambda: os.nice(10)
    with open(log, "a") as f:
        subprocess.Popen([sys.executable, __file__, *args], stdin=subprocess.DEVNULL, stdout=f,
                         stderr=subprocess.STDOUT, close_fds=True, **kw)
    return log


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--max-gb", type=float, default=float(os.environ.get("RATCHET_TARGET_MAX_GB", 10)))
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="say what would be removed, and remove nothing")
    mode.add_argument("--hook", action="store_true",
                      help="for a Claude Code hook: check, and remove in a process of its own, saying so in JSON")
    args = ap.parse_args()
    repo = Path(__file__).resolve().parent.parent
    if args.hook:
        # A hook must never get in the session's way: any failure goes to the log, and the hook says nothing.
        try:
            return hook(repo, args.max_gb)
        except Exception:
            try:
                log = cache_dir() / "trim-targets.log"
                log.parent.mkdir(parents=True, exist_ok=True)
                with open(log, "a") as f:
                    traceback.print_exc(file=f)
            except OSError:
                pass
            return 0

    status = 0
    for tree, target, gb, why, want in plan(repo, args.max_gb):
        if why is None:
            print(f"keep    {gb:6.1f} GB  {target}")
            if want and not args.dry_run:
                (target / MARK).write_text(want + "\n")
            continue
        print(f"{'would remove' if args.dry_run else 'remove'}  {gb:6.1f} GB  {target}: {why}")
        if not args.dry_run and not remove(tree, target):
            status = 1
    return status


def hook(repo: Path, max_gb: float) -> int:
    going = [(t, gb, why) for _, t, gb, why, _ in plan(repo, max_gb) if why]
    if not going:
        return 0
    log = detach(["--max-gb", str(max_gb)])
    what = "; ".join(f"{t} ({gb:.1f} GB, {why})" for t, gb, why in going)
    print(json.dumps({
        "systemMessage": f"Removing cargo target directories in the background: {what}. Log: {log}",
        "hookSpecificOutput": {
            "hookEventName": "SessionStart",
            "additionalContext": f"scripts/trim-targets.py is removing these target directories in the "
                                 f"background: {what}. The next build there starts over, taking "
                                 f"dependencies from sccache; if it waits on a file lock, that is the "
                                 f"removal finishing.",
        },
    }))
    return 0


if __name__ == "__main__":
    sys.exit(main())

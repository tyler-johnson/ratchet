# A stand-in for tmux, rex and herdr, so the mux tests never open a session in a person's real
# multiplexer. KIND, STATE and LOG are set by the lines the test puts above this file, so the fake
# depends on no variable that might not reach it: KIND picks which one it plays, LOG gets every call as
# a JSON line (except with FAKE_MUX_QUIET, for what the test does as a person), and STATE/sessions.json
# holds its sessions. What is typed into a session (tmux send-keys, rex send, herdr pane run once its
# command runs) is appended to STATE/<label>.in, which a fake agent reads; a session's screen is what
# its command printed. A session's command runs as a real process in its own process group, so closing
# the session hangs it up as a terminal closing would.
import fcntl
import json
import os
import shlex
import signal
import subprocess
import sys
import time

DB = os.path.join(STATE, "sessions.json")


def locked(change=None):
    os.makedirs(STATE, exist_ok=True)
    with open(os.path.join(STATE, "lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            with open(DB) as f:
                db = json.load(f)
        except (OSError, ValueError):
            db = {"next": 1, "sessions": []}
        if change is not None:
            out = change(db)
            with open(DB + ".tmp", "w") as f:
                json.dump(db, f)
            os.replace(DB + ".tmp", DB)
            return out
        return db


def find(db, **want):
    for s in db["sessions"]:
        if all(s.get(k) == v for k, v in want.items()):
            return s
    return None


def open_session(label, cwd, cmd=None):
    def add(db):
        n = db["next"]
        db["next"] = n + 1
        if KIND == "tmux":
            ids = {"id": "$%d" % n, "pane": "%%%d" % n}
        elif KIND == "rex":
            ids = {"id": "session:0000-%04d" % n, "pane": "block:0000-%04d" % n}
        else:
            ids = {"id": "w%d" % n, "pane": "w%d:p1" % n}
        s = dict(ids, label=label, cwd=cwd, open=True, exit=None, pgid=None)
        db["sessions"].append(s)
        return s

    s = locked(add)
    if cmd:
        start(s["id"], cwd, cmd)
    return s


def start(sid, cwd, cmd):
    out = open(out_path(sid), "ab")
    subprocess.Popen(
        [sys.executable, os.path.abspath(__file__), "__run", sid] + cmd,
        cwd=cwd,
        stdin=subprocess.DEVNULL,
        stdout=out,
        stderr=out,
        start_new_session=True,
    )


def run(sid, cmd):
    child = subprocess.Popen(cmd)

    def note(db):
        s = find(db, id=sid)
        s["pgid"] = os.getpgid(0)

    locked(note)
    code = child.wait()

    def done(db):
        find(db, id=sid)["exit"] = code

    locked(done)


def close(sid):
    def shut(db):
        s = find(db, id=sid, open=True)
        if s is None:
            return None
        s["open"] = False
        return s.get("pgid")

    pgid = locked(shut)
    if pgid:
        try:
            os.killpg(pgid, signal.SIGHUP)
        except OSError:
            pass
    return pgid is not None or True


def fail(msg, code=1):
    sys.stderr.write(msg + "\n")
    sys.exit(code)


def out_path(sid):
    return os.path.join(STATE, sid.replace(":", "_").replace("$", "s") + ".out")


def typed(s, text):
    with open(os.path.join(STATE, s["label"] + ".in"), "a") as f:
        f.write(text)


def screen(s):
    try:
        with open(out_path(s["id"])) as f:
            sys.stdout.write(f.read())
    except OSError:
        pass


def tmux(args):
    if args[:1] == ["-L"]:
        args = args[2:]
    verb = args[0]
    if verb == "list-sessions":
        live = [s for s in locked()["sessions"] if s["open"]]
        if not live:
            fail("no server running on /fake")
        for s in live:
            print(s["id"], s["label"])
    elif verb == "new-session":
        first = args[: args.index(";")] if ";" in args else args
        label = first[first.index("-s") + 1]
        cwd = first[first.index("-c") + 1]
        cmd = first[first.index("--") + 1 :]
        if find(locked(), label=label, open=True):
            fail("duplicate session: " + label)
        s = open_session(label, cwd, cmd)
        print(s["id"], s["pane"], s["label"])
    elif verb == "display-message":
        target = args[args.index("-t") + 1]
        key = "pane" if target.startswith("%") else "id"
        s = find(locked(), **{key: target, "open": True})
        if s is None:
            fail("can't find " + target)
        if key == "id":
            print(s["label"])
        elif s["exit"] is None:
            print("0  ")
        elif s["exit"] < 0:
            print("1  %d" % -s["exit"])
        else:
            print("1 %d " % s["exit"])
    elif verb == "send-keys":
        pane = args[args.index("-t") + 1]
        s = find(locked(), pane=pane, open=True)
        if s is None:
            fail("can't find pane: " + pane)
        typed(s, args[args.index("-l") + 1] if "-l" in args else "\n")
    elif verb == "capture-pane":
        pane = args[args.index("-t") + 1]
        s = find(locked(), pane=pane, open=True)
        if s is None:
            fail("can't find pane: " + pane)
        screen(s)
    elif verb == "kill-session":
        target = args[args.index("-t") + 1]
        if find(locked(), id=target, open=True) is None:
            fail("can't find session: " + target)
        close(target)
    else:
        fail("fake tmux doesn't know " + verb)


def rex(args):
    verb = args[0]
    if verb == "ls":
        live = [s for s in locked()["sessions"] if s["open"]]
        print(json.dumps({"sessions": [{"session_id": s["id"], "label": s["label"]} for s in live]}))
    elif verb == "new":
        label = args[1]
        cwd = args[args.index("-c") + 1]
        cmd = args[args.index("--") + 1 :]
        s = open_session(label, cwd, cmd)
        print(json.dumps({
            "session_id": s["id"],
            "initial_windows": [{"window_id": "window:x", "block_ids": [s["pane"]], "revision": 1}],
        }))
    elif verb == "wait":
        block = args[1]
        while True:
            s = find(locked(), pane=block)
            if s is None or not s["open"]:
                sys.exit(1)
            if s["exit"] is not None:
                sys.exit(s["exit"] if s["exit"] >= 0 else 1)
            time.sleep(0.05)
    elif verb == "block" and args[1] == "call":
        block = args[args.index("-b") + 1]
        s = find(locked(), pane=block, open=True)
        if s is None:
            fail("block not found: " + block)
        if s["exit"] is None:
            print(json.dumps({"last_exit": None}))
        elif s["exit"] < 0:
            print(json.dumps({"last_exit": {"exit_code": -1, "error": "signal: killed"}}))
        else:
            print(json.dumps({"last_exit": {"exit_code": s["exit"]}}))
    elif verb == "kill":
        target = args[1]
        if not target.startswith("session:"):
            fail("the fake refuses anything but a full session id: " + target)
        if find(locked(), id=target, open=True) is None:
            fail("no session " + target)
        close(target)
    elif verb in ("send", "send-key", "capture"):
        block = args[args.index("-b") + 1]
        s = find(locked(), pane=block, open=True)
        if s is None:
            fail("block not found: " + block)
        if verb == "capture":
            screen(s)
        else:
            typed(s, args[-1] if verb == "send" else "\n")
    elif verb == "focus":
        pass
    else:
        fail("fake rex doesn't know " + verb)


def herdr(args):
    group, verb = args[0], args[1]
    info = lambda s: {"workspace_id": s["id"], "label": s["label"], "number": 1, "focused": False,
                      "pane_count": 1, "tab_count": 1, "active_tab_id": s["id"] + ":t1",
                      "agent_status": "unknown"}
    if (group, verb) == ("workspace", "list"):
        live = [info(s) for s in locked()["sessions"] if s["open"]]
        print(json.dumps({"id": "1", "result": {"type": "workspace_list", "workspaces": live}}))
    elif (group, verb) == ("workspace", "create"):
        label = args[args.index("--label") + 1]
        cwd = args[args.index("--cwd") + 1]
        s = open_session(label, cwd)
        print(json.dumps({"id": "1", "result": {
            "type": "workspace_created", "workspace": info(s),
            "tab": {"tab_id": s["id"] + ":t1"}, "root_pane": {"pane_id": s["pane"]}}}))
    elif (group, verb) == ("pane", "run"):
        pane, line = args[2], args[3]
        s = find(locked(), pane=pane, open=True)
        if s is None:
            fail(json.dumps({"error": "pane_not_found"}))
        # The workspace's shell reads the line; with FAKE_MUX_DEAF, a shell that never does. Once a
        # command runs there, a line is typed into it.
        if s.get("pgid"):
            typed(s, line + "\n")
        elif not os.environ.get("FAKE_MUX_DEAF"):
            start(s["id"], s["cwd"], shlex.split(line))
        print(json.dumps({"id": "1", "result": {"type": "ok"}}))
    elif (group, verb) == ("pane", "read"):
        s = find(locked(), pane=args[2], open=True)
        if s is None:
            fail(json.dumps({"error": "pane_not_found"}))
        screen(s)
    elif (group, verb) == ("workspace", "get"):
        s = find(locked(), id=args[2], open=True)
        if s is None:
            fail(json.dumps({"error": "workspace_not_found"}))
        print(json.dumps({"id": "1", "result": {"type": "workspace_info", "workspace": info(s)}}))
    elif (group, verb) == ("workspace", "close"):
        if find(locked(), id=args[2], open=True) is None:
            fail(json.dumps({"error": "workspace_not_found"}))
        close(args[2])
        print(json.dumps({"id": "1", "result": {"type": "ok"}}))
    elif (group, verb) == ("workspace", "focus"):
        print(json.dumps({"id": "1", "result": {"type": "ok"}}))
    else:
        fail("fake herdr doesn't know %s %s" % (group, verb))


def main():
    args = sys.argv[1:]
    if args[:1] == ["__run"]:
        return run(args[1], args[2:])
    if not os.environ.get("FAKE_MUX_QUIET"):
        with open(LOG, "a") as f:
            f.write(json.dumps([KIND] + args) + "\n")
    {"tmux": tmux, "rex": rex, "herdr": herdr}[KIND](args)


main()

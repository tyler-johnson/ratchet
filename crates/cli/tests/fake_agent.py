# A fake agent, for the session tests: no real coding agent ever runs.
#
#   fake_agent.py plugin <name>          an agent plugin speaking the protocol (docs/plugins.md, the agent role)
#   fake_agent.py session <mode> <prompt>  the program its `launch` and `resume` give, run in a fake mux session
#
# The plugin's section of ratchet.toml says where it keeps things (`state`), which scenario its sessions
# play (`scenario`, a JSON file), and whether it is `local` or `hosted`. Every agent method it is asked is
# appended to <state>/calls.jsonl, with the text of the memory file when it is given one.
#
# A scenario is { "launch": [steps], "resume": [[steps], [steps], ...] }, one list per resume in order
# (the last repeats). A step: ["report", what, text...], ["wait", text] (until the session was typed
# text holding it), ["commit", path, content], ["write", path, content], ["push"], ["propose"],
# ["sleep", seconds], ["exit", code], ["env", file], ["output", json] (a pipeline step's answer, written
# to $RATCHET_OUTPUT).
#
# Hosted: `launch` writes <state>/hosted-<n>.json as {"state": "running"} and gives the handle n; its
# `status` reads the file back, so the test drives a hosted agent by writing that file.
import json
import os
import subprocess
import sys
import time


def append(path, obj):
    with open(path, "a") as f:
        f.write(json.dumps(obj) + "\n")


def counter(state, name):
    path = os.path.join(state, "count-" + name)
    try:
        n = int(open(path).read())
    except (OSError, ValueError):
        n = 0
    open(path, "w").write(str(n + 1))
    return n


def plugin(name):
    req = json.loads(sys.stdin.readline())
    cfg = req.get("config") or {}
    state = cfg.get("state", ".")
    os.makedirs(state, exist_ok=True)

    def done(result):
        sys.stdout.write(json.dumps({"done": result}) + "\n")
        sys.stdout.flush()

    if req.get("protocol") != 1:
        sys.stdout.write(json.dumps({"error": "fake agent speaks protocol 1"}) + "\n")
        return
    op = req.get("op")
    if op == "describe":
        return done({"protocol": 1, "name": name, "version": "0", "roles": ["agent"], "config": name})
    if op != "agent":
        return done({})
    method = req.get("method")
    params = req.get("params") or {}
    hosted = cfg.get("kind") == "hosted"
    call = {"agent": name, "method": method, "params": params}
    if params.get("memory"):
        try:
            call["memory_text"] = open(params["memory"]).read()
        except OSError:
            pass
    for key in ("settings", "charter"):
        if params.get(key):
            try:
                call[key + "_text"] = open(params[key]).read()
                call[key + "_writable"] = os.access(params[key], os.W_OK)
            except OSError:
                pass
    append(os.path.join(state, "calls.jsonl"), call)
    if method == "describe":
        return done({"kind": "hosted" if hosted else "local", "resume": True, "status": hosted,
                     "usage": True, "prompt": hosted, "asks": False, "stop": hosted})
    if method == "check":
        if os.path.exists(os.path.join(state, "broken")):
            return done({"ok": False, "installed": True, "logged_in": False, "why": "not logged in"})
        if os.path.exists(os.path.join(state, "exhausted")):
            return done({"ok": True, "installed": True, "logged_in": True,
                         "limits": {"exhausted": True, "resets": "in an hour"}})
        return done({"ok": True, "installed": True, "logged_in": True, "limits": None})
    if method in ("launch", "resume"):
        if hosted:
            n = counter(state, "hosted") + 1
            with open(os.path.join(state, "hosted-%d.json" % n), "w") as f:
                json.dump({"state": "running"}, f)
            return done({"handle": {"n": n}, "url": "https://agents.example/run/%d" % n})
        env = {"FAKE_AGENT_STATE": state, "FAKE_AGENT_SCENARIO": cfg.get("scenario", "")}
        return done({"argv": [sys.executable, os.path.abspath(__file__), "session", method,
                              params.get("prompt", "")], "env": env})
    if method == "status":
        if not hosted:
            return done({"state": "unknown"})
        n = (params.get("handle") or {}).get("n")
        try:
            with open(os.path.join(state, "hosted-%s.json" % n)) as f:
                return done(json.load(f))
        except (OSError, ValueError):
            return done({"state": "unknown"})
    if method == "ask":
        # A document task: the answer the config gives, or a handle to come back with, then the answer.
        if cfg.get("ask_waits") and not params.get("resume"):
            return done({"waiting": "fake-handle"})
        return done({"text": cfg.get("ask_answer", "") or ("answer to " + params.get("role", ""))})
    if method == "usage":
        return done({"input_tokens": 1200, "output_tokens": 340, "cost": "0.02 USD"})
    return done({})


def git(*args):
    return subprocess.run(["git", "-c", "user.name=agent", "-c", "user.email=agent", "-c",
                           "commit.gpgsign=false"] + list(args), capture_output=True, text=True)


def session(mode, prompt):
    state = os.environ["FAKE_AGENT_STATE"]
    scenario = json.load(open(os.environ["FAKE_AGENT_SCENARIO"]))
    sid = os.environ.get("RATCHET_SESSION", "")
    inbox = os.path.join(os.environ.get("FAKE_MUX_STATE", state), sid + ".in")
    steps = scenario.get(mode, [])
    if mode == "resume":
        n = counter(state, "resume-" + sid)
        steps = steps[min(n, len(steps) - 1)] if steps else []
    log = os.path.join(state, "sessions.jsonl")
    append(log, {"session": sid, "mode": mode, "prompt": prompt, "cwd": os.getcwd()})
    for step in steps:
        op = step[0]
        if op == "report":
            r = subprocess.run(["ratchet", "session", "report"] + step[1:], capture_output=True, text=True)
            append(log, {"session": sid, "report": step[1], "code": r.returncode,
                         "out": r.stdout + r.stderr})
        elif op == "wait":
            until = time.time() + 30
            while True:
                try:
                    if step[1] in open(inbox).read():
                        break
                except OSError:
                    pass
                if time.time() > until:
                    append(log, {"session": sid, "gave_up_waiting_for": step[1]})
                    sys.exit(3)
                time.sleep(0.05)
        elif op in ("commit", "write"):
            os.makedirs(os.path.dirname(step[1]) or ".", exist_ok=True)
            open(step[1], "w").write(step[2])
            if op == "commit":
                git("add", step[1])
                git("commit", "--quiet", "-m", "agent: " + step[1])
        elif op == "push":
            r = git("push", "--quiet")
            append(log, {"session": sid, "push": r.returncode, "out": r.stderr})
        elif op == "propose":
            r = subprocess.run(["ratchet", "--push", "origin", "propose"], capture_output=True, text=True)
            append(log, {"session": sid, "propose": r.returncode, "out": r.stdout + r.stderr})
        elif op == "sleep":
            time.sleep(step[1])
        elif op == "exit":
            sys.exit(step[1])
        elif op == "env":
            with open(step[1], "w") as f:
                json.dump(dict(os.environ), f)
        elif op == "output":
            # A pipeline step's answer, where the runner says to write it; JSON as given.
            with open(os.environ["RATCHET_OUTPUT"], "w") as f:
                f.write(step[1] if isinstance(step[1], str) else json.dumps(step[1]))


if sys.argv[1] == "plugin":
    plugin(sys.argv[2])
else:
    session(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")

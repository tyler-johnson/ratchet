# A stand-in for the Codex CLI, for tests: no real Codex runs, and nothing reaches an account.
#
# Its state directory is STATE, set by the line the test puts above this file, so it depends on no
# variable reaching it; every call is appended to <state>/calls.jsonl. What it plays:
#
#   codex --version                    prints a version
#   codex login status                 "Logged in using an API key", or "Not logged in" (exit 1) once
#                                      <state>/logged-out exists
#   codex app-server                   JSON-RPC on stdio: initialize, then account/rateLimits/read
#                                      answered with <state>/used percent of a five-hour window
#   codex exec ... -o FILE -           a one-shot task: the answer, as {"text": ...} when given
#                                      --output-schema, written to FILE
#   codex [flags] PROMPT               an interactive session: it records a rollout under
#   codex resume ID [flags] PROMPT     $CODEX_HOME/sessions, as Codex does, and, in a ratchet session,
#                                      reports started and then ready with <state>/answer
import json
import os
import subprocess
import sys
import time

STATE = globals().get("STATE") or "."


def append(name, obj):
    with open(os.path.join(STATE, name), "a") as f:
        f.write(json.dumps(obj) + "\n")


def read(name, default=""):
    try:
        return open(os.path.join(STATE, name)).read().strip()
    except OSError:
        return default


def value_of(args, flag):
    if flag in args:
        i = args.index(flag)
        if i + 1 < len(args):
            return args[i + 1]
    return None


def app_server():
    for line in sys.stdin:
        try:
            m = json.loads(line)
        except ValueError:
            continue
        append("calls.jsonl", {"app_server": m})
        if m.get("method") == "initialize":
            print(json.dumps({"id": m["id"], "result": {"userAgent": "fake"}}), flush=True)
        elif m.get("method") == "account/rateLimits/read":
            used = float(read("used", "10"))
            print(json.dumps({"id": m["id"], "result": {"rateLimits": {
                "primary": {"usedPercent": used, "windowDurationMins": 300, "resetsAt": int(time.time()) + 3600},
                "secondary": None}}}), flush=True)


def session(args):
    home = os.environ.get("CODEX_HOME") or os.path.join(os.environ.get("HOME", "."), ".codex")
    day = os.path.join(home, "sessions", "2026", "12", "01")
    os.makedirs(day, exist_ok=True)
    n = len([f for f in os.listdir(day) if f.startswith("rollout-")]) + 1
    sid = "fake-session-%d" % n
    with open(os.path.join(day, "rollout-%d-%s.jsonl" % (n, sid)), "w") as f:
        f.write(json.dumps({"type": "session_meta", "payload": {"id": sid, "cwd": os.getcwd()}}) + "\n")
        for total in (100, 1500):
            f.write(json.dumps({"type": "event_msg", "payload": {"type": "token_count", "info": {
                "total_token_usage": {"input_tokens": total, "cached_input_tokens": total // 2,
                                      "output_tokens": total // 10}},
                "rate_limits": {"primary": {"used_percent": float(read("used", "10")), "window_minutes": 300,
                                            "resets_at": int(time.time()) + 3600}}}}) + "\n")
    if os.environ.get("RATCHET_SESSION"):
        for report in (["started"], ["ready", read("answer", "codex looked")]):
            r = subprocess.run(["ratchet", "session", "report"] + report, capture_output=True, text=True)
            append("calls.jsonl", {"report": report, "code": r.returncode, "out": r.stdout + r.stderr})


def main():
    args = sys.argv[1:]
    append("calls.jsonl", {"argv": args, "cwd": os.getcwd(),
                           "codex_home": os.environ.get("CODEX_HOME", "")})
    if args == ["--version"]:
        print("codex-cli 0.0.0-fake")
    elif args[:2] == ["login", "status"]:
        if os.path.exists(os.path.join(STATE, "logged-out")):
            print("Not logged in")
            sys.exit(1)
        print("Logged in using an API key")
    elif args[:1] == ["app-server"]:
        app_server()
    elif "exec" in args:
        task = sys.stdin.read()
        schema = value_of(args, "--output-schema")
        append("calls.jsonl", {"exec_stdin": task, "schema": open(schema).read() if schema else None})
        answer = read("answer", "reviewed: " + task.splitlines()[0] if task else "")
        out = value_of(args, "-o")
        with open(out, "w") as f:
            f.write(json.dumps({"text": answer}) if schema else answer)
        print("a transcript nobody reads")
    else:
        session(args)


main()

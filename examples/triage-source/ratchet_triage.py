#!/usr/bin/env python3
"""ratchet-triage: an example source plugin for reports that carry personal data.

Some signals can't cross into delivery as they are: a feedback report with a customer's document, a
session recording, a support ticket. The process says they are diagnosed in a controlled place and
only typed fields cross. This plugin is that boundary. It runs the team's own triage command, where the
reports are, reads one JSON object a line from it, and signs a signal per item from fields it checks
against closed lists. Free text never crosses: the summary is built here from those fields, and any
text the command passes is only digested.

The triage command is the team's: a script, or an agent's skill run headless, that reads what's new
since a cursor and prints, per report:

    {"id": "fb-1", "created": "2026-11-29T10:00:00Z", "kind": "wrong-finding", "severity": "high",
     "about": "extension", "layer": "positioning", "replay": "exact", "key": "positioning:resolve-none",
     "digest": "sha256:<hex of the report>"}

`text` instead of `digest` is digested and dropped. Fields not listed below are ignored; a value
outside its list is replaced by `other`, or the item is skipped when it can't be read at all, and the
plugin says how many were skipped without echoing them.

Nothing free-form crosses, not even in an id. The report's id is kept only as a keyed digest
(`h:<hex>`), so `resolved_command` gets that digest and the team's tool maps it back. The key that
gathers repeated reports is built here, `<kind>:<about>:<layer>`, and the item's own `key` is ignored.
`created` must be an ISO 8601 time. With a secret in `$RATCHET_TRIAGE_SALT` (or `[triage] salt_env`),
digests are HMACs, so a short text, as an address, can't be found by trying guesses against it.

Configure, in ratchet.toml:

    [plugins]
    triage = ["python3", "examples/triage-source/ratchet_triage.py"]

    [[seat]]
    name = "src/triage"
    key = "ed25519:..."
    root = false
    caps = ["emit/signal *"]

    [source.triage]
    seat = "src/triage"
    key_env = "RATCHET_SOURCE_TRIAGE_KEY"
    kinds = ["signal"]

    [triage]
    command = ["python3", "-I", "tools/triage.py", "--since", "{cursor}"]
    source = "feedback"                       # the signals' `source`
    kinds = ["wrong-finding", "broken", "idea"]
    abouts = ["extension", "console"]
    layers = ["extraction", "positioning", "actions", "agent", "config"]
    sensitivity = "personal"                  # public, internal or personal
    resolved_command = ["python3", "-I", "tools/triage.py", "--resolved", "{id}"]   # optional
"""

import hashlib
import hmac
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "plugins", "sdk", "python"))

from ratchet_plugin import describe, draft, serve  # noqa: E402

SEVERITIES = ("low", "medium", "high", "critical")
REPLAYS = ("exact", "partial", "none")
SENSITIVITIES = ("public", "internal", "personal")
DIGEST = re.compile(r"(?:sha256|hmac-sha256):[0-9a-f]{64}")
WORD = re.compile(r"[a-z0-9][a-z0-9._-]{0,31}")
TIME = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}(?::[0-9]{2}(?:\.[0-9]{1,9})?)?(?:Z|[+-][0-9]{2}:[0-9]{2})")
HASHED = re.compile(r"h:[0-9a-f]{40}")


def salt(cfg):
    name = cfg.get("salt_env") or "RATCHET_TRIAGE_SALT"
    value = os.environ.get(str(name), "")
    return value.encode("utf-8") if value else None


def keyed(cfg, data):
    """A digest of `data`: an HMAC under the team's secret when there is one."""
    s = salt(cfg)
    if s:
        return "hmac-sha256:" + hmac.new(s, data, hashlib.sha256).hexdigest()
    return "sha256:" + hashlib.sha256(data).hexdigest()


def hashed_id(cfg, ident):
    s = salt(cfg) or b"ratchet-triage-id"
    return "h:" + hmac.new(s, str(ident).encode("utf-8"), hashlib.sha256).hexdigest()[:40]


def config_list(cfg, name):
    v = cfg.get(name) or []
    return [str(x) for x in v if isinstance(x, str) and WORD.fullmatch(x)]


def pick(value, allowed, fallback="other"):
    """The value if it's one of the allowed, else the fallback: nothing free crosses."""
    return value if isinstance(value, str) and value in allowed else fallback


def to_signal(cfg, item):
    """One triaged item as a signal draft, or None when it can't be read safely."""
    if not isinstance(item, dict):
        return None
    ident = item.get("id")
    if not isinstance(ident, (str, int)) or not str(ident) or len(str(ident)) > 400:
        return None
    digest = item.get("digest")
    if not (isinstance(digest, str) and DIGEST.fullmatch(digest)):
        text = item.get("text")
        if not isinstance(text, str):
            return None
        digest = keyed(cfg, text.encode("utf-8"))
    kind = pick(item.get("kind"), config_list(cfg, "kinds"))
    about = pick(item.get("about"), config_list(cfg, "abouts"))
    layer = pick(item.get("layer"), config_list(cfg, "layers"), fallback="unknown")
    created = item.get("created")
    body = {
        "source": str(cfg.get("source") or "triage")[:64],
        "external_id": hashed_id(cfg, ident),
        "digest": digest,
        "summary": ("%s report on %s, %s" % (kind, about, layer))[:140],
        "tags": [kind, layer],
        "about": about,
        "key": "%s:%s:%s" % (kind, about, layer),
        "replay": pick(item.get("replay"), REPLAYS, fallback="none"),
        "sensitivity": pick(cfg.get("sensitivity"), SENSITIVITIES, fallback="personal"),
        "observed": created if isinstance(created, str) and TIME.fullmatch(created) else "",
    }
    if item.get("severity") in SEVERITIES:
        body["severity"] = item["severity"]
    return draft("signal", body, dedupe=["source", "external_id"])


def command(cfg, name, **values):
    argv = cfg.get(name)
    if not isinstance(argv, list) or not argv or not all(isinstance(a, str) for a in argv):
        raise RuntimeError("set [triage] %s to a command, as a list" % name)
    return [a.format(**values) if "{" in a else a for a in argv]


def pull(p):
    cfg = p.config or {}
    cursor = p.ask("kv-get", {"key": "cursor"}) or ""
    argv = command(cfg, "command", cursor=cursor)
    out = subprocess.run(argv, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=1800)
    if out.returncode != 0:
        raise RuntimeError("the triage command exited %d (its own output stays on this machine)" % out.returncode)
    drafts, skipped, newest = [], 0, cursor
    for line in out.stdout.splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            item = json.loads(line)
        except ValueError:
            skipped += 1
            continue
        d = to_signal(cfg, item)
        if d is None:
            skipped += 1
            continue
        drafts.append(d)
        if d["body"]["observed"] > newest:
            newest = d["body"]["observed"]
    if skipped:
        p.say("triage: %d item(s) couldn't be read safely and were skipped" % skipped)
    if not drafts:
        p.say("triage: nothing new")
        return {"signed": 0, "skipped": skipped}
    results = p.sign(drafts)
    new = sum(1 for r in results if not r.get("skipped"))
    p.ask("kv-set", {"key": "cursor", "value": newest})
    p.say("triage: %d new signal(s), %d already in the ledger" % (new, len(results) - new))
    return {"signed": new, "skipped": skipped}


def resolved(p):
    cfg = p.config or {}
    if not cfg.get("resolved_command"):
        return {"resolved": False}
    external = ((p.request.get("signal") or {}).get("body") or {}).get("external_id", "")
    if not HASHED.fullmatch(str(external)):
        return {"resolved": False}
    out = subprocess.run(command(cfg, "resolved_command", id=external), stdin=subprocess.DEVNULL,
                         capture_output=True, text=True, timeout=300)
    return {"resolved": out.returncode == 0}


def handle(p):
    if p.op == "describe":
        return describe(
            "triage",
            roles=["source"],
            commands=[("pull", "run the triage command and bring its typed findings in as signals")],
            config="triage",
            emits=["signal"],
        )
    if p.op == "command" and p.command == "pull":
        return pull(p)
    if p.op == "signal-resolved":
        return resolved(p)
    raise RuntimeError("ratchet-triage has no %s %s" % (p.op, p.command))


if __name__ == "__main__":
    serve(handle)

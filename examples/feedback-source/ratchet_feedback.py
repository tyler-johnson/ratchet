#!/usr/bin/env python3
"""ratchet-feedback: an example source plugin. It brings feedback from an app's in-app feedback system in
as signals, and reports back when a signal's proposal lands.

The feedback API here is a stand-in: `GET {api}/feedback?since=<cursor>` lists items as
`{"id", "category", "app_version", "severity", "text", "created", "key"}`, and
`POST {api}/feedback/<id>/resolved` marks one addressed. Point `[feedback] api` at your own system.

Privacy: the ledger is permanent and shared. A signal holds the item's opaque id, a digest of its text,
and a summary this plugin writes from the category and version, never the customer's words. The text
stays in the feedback system. Set `store_content = true` on the source to opt in to more.

Configure, in ratchet.toml:

    [plugins]
    feedback = ["python", "examples/feedback-source/ratchet_feedback.py"]

    [source.feedback]
    seat = "src/feedback"
    key_env = "RATCHET_SOURCE_FEEDBACK_KEY"
    kinds = ["signal"]

    [feedback]
    api = "https://feedback.internal.example"
"""

import hashlib
import json
import os
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "plugins", "sdk", "python"))

from ratchet_plugin import describe, draft, serve  # noqa: E402

SEVERITIES = ("low", "medium", "high", "critical")


def api(p):
    url = (p.config or {}).get("api")
    if not url:
        raise RuntimeError("set [feedback] api in ratchet.toml")
    return url.rstrip("/")


def get_json(url):
    with urllib.request.urlopen(url, timeout=30) as r:
        return json.loads(r.read().decode("utf-8"))


def post_json(url, body):
    data = json.dumps(body).encode("utf-8")
    req = urllib.request.Request(url, data=data, method="POST", headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.status


def to_signal(item):
    """One feedback item as a signal draft: an id, a digest, a summary of our own words."""
    text = str(item.get("text", ""))
    category = str(item.get("category", "feedback"))
    body = {
        "source": "feedback",
        "external_id": str(item["id"]),
        "digest": "sha256:" + hashlib.sha256(text.encode("utf-8")).hexdigest(),
        "summary": "%s feedback, app %s" % (category, item.get("app_version", "?")),
        "tags": [category],
        "observed": str(item.get("created", "")),
    }
    if item.get("severity") is not None:
        body["severity"] = item["severity"]
    if item.get("key"):
        body["key"] = str(item["key"])
    return draft("signal", body, dedupe=["source", "external_id"])


def pull(p):
    cursor = p.ask("kv-get", {"key": "cursor"}) or ""
    items = get_json("%s/feedback?since=%s" % (api(p), cursor))
    if not items:
        p.say("feedback: nothing new")
        return {"signed": 0}
    results = p.sign([to_signal(i) for i in items])
    new = sum(1 for r in results if not r.get("skipped"))
    p.ask("kv-set", {"key": "cursor", "value": max(str(i.get("created", "")) for i in items)})
    p.say("feedback: %d new signal(s), %d already in the ledger" % (new, len(results) - new))
    return {"signed": new}


def handle(p):
    if p.op == "describe":
        return describe(
            "feedback",
            roles=["source"],
            commands=[("pull", "bring new feedback in as signals")],
            config="feedback",
            emits=["signal"],
        )
    if p.op == "command" and p.command == "pull":
        return pull(p)
    if p.op == "intake":
        payload = p.request.get("payload") or {}
        items = payload if isinstance(payload, list) else [payload]
        return {"drafts": [to_signal(i) for i in items]}
    if p.op == "signal-resolved":
        signal = p.request.get("signal") or {}
        external = signal.get("body", {}).get("external_id")
        proposal = (p.request.get("proposal") or {}).get("short", "")
        status = post_json("%s/feedback/%s/resolved" % (api(p), external), {"proposal": proposal})
        return {"resolved": 200 <= status < 300}
    raise RuntimeError("ratchet-feedback has no %s %s" % (p.op, p.command))


if __name__ == "__main__":
    serve(handle)

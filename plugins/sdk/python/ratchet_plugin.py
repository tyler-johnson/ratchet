"""The plugin's end of the ratchet plugin protocol, version 1 (docs/plugins.md), for Python 3.9+.

A plugin is an executable that reads one JSON request line on stdin and writes JSON lines on stdout:
`{"say": text}` for the user, `{"ask": method, "id": n, "params": {...}}` to call the core (whose answer
comes back on stdin), and finally `{"done": result}` or `{"error": text}`. Nothing else may go to stdout;
use stderr for logs.

A plugin never holds a member's key. It drafts events, and the core checks and signs them.
"""

import json
import sys

PROTOCOL = 1


class Plugin:
    """One request being served."""

    def __init__(self, request, stdin=None, stdout=None):
        self.request = request
        self._in = stdin or sys.stdin
        self._out = stdout or sys.stdout
        self._next = 0

    @property
    def op(self):
        return self.request.get("op", "")

    @property
    def config(self):
        return self.request.get("config") or {}

    @property
    def command(self):
        return self.request.get("command", "")

    @property
    def args(self):
        return list(self.request.get("args") or [])

    def _send(self, message):
        self._out.write(json.dumps(message) + "\n")
        self._out.flush()

    def say(self, text):
        """Writes a line for the user."""
        self._send({"say": str(text)})

    def ask(self, method, params=None):
        """Calls the core and waits for its answer. Raises RuntimeError with the core's refusal."""
        self._next += 1
        ident = self._next
        self._send({"ask": method, "id": ident, "params": params or {}})
        line = self._in.readline()
        if not line:
            raise RuntimeError("the core closed before answering")
        reply = json.loads(line)
        if reply.get("id") != ident:
            raise RuntimeError("the core answered another question")
        if "error" in reply:
            raise RuntimeError(reply["error"])
        return reply.get("result")

    def sign(self, drafts):
        """Asks the core to check and sign drafts now; returns one result per draft."""
        return self.ask("sign", {"drafts": list(drafts)})


def draft(kind, body, refs=None, dedupe=None):
    """A draft event. `dedupe` names body fields: the core skips the draft if this signer already made an
    event of the kind with the same values. A body may name an earlier draft of one call as "$draft:N"."""
    d = {"kind": kind, "body": body}
    if refs:
        d["refs"] = list(refs)
    if dedupe:
        d["dedupe"] = list(dedupe)
    return d


def describe(name, version="0.1.0", roles=(), commands=(), hooks=(), config=None, kinds=(), emits=(), queries=()):
    """A `describe` answer. `commands` are (name, about) pairs; `kinds` dicts with name, schema, trust."""
    return {
        "protocol": PROTOCOL,
        "name": name,
        "version": version,
        "roles": list(roles),
        "commands": [{"name": n, "about": a} for n, a in commands],
        "hooks": list(hooks),
        "config": config,
        "kinds": list(kinds),
        "emits": list(emits),
        "queries": list(queries),
    }


def serve(handler, stdin=None, stdout=None):
    """Serves one request: reads it, calls `handler(plugin)`, and writes its result, or its error."""
    stdin = stdin or sys.stdin
    stdout = stdout or sys.stdout
    line = stdin.readline()
    if not line:
        return
    request = json.loads(line)
    plugin = Plugin(request, stdin, stdout)
    try:
        if request.get("protocol") != PROTOCOL:
            raise RuntimeError("this plugin speaks protocol %d, and the core wrote %r" % (PROTOCOL, request.get("protocol")))
        result = handler(plugin)
        plugin._send({"done": result if result is not None else {}})
    except Exception as e:  # report every failure to the core, never a traceback on stdout
        plugin._send({"error": str(e)})

# A feedback source plugin

`ratchet_feedback.py` brings an app's in-app feedback in as signals, and reports back when a signal's proposal lands.
It is the worked example of [plugins](../../docs/plugins.md) §13: about 100 lines of Python, using the SDK in
`plugins/sdk/python`. The feedback API it calls is a stand-in; point `[feedback] api` at your own system.

```toml
[[seat]]
name = "src/feedback"
key = "ed25519:..."           # ratchet key new --name feedback
root = false
caps = ["emit/signal *"]

[plugins]
feedback = ["python", "examples/feedback-source/ratchet_feedback.py"]
flow = ""                     # defines the signal kind

[source.feedback]
seat = "src/feedback"
key_env = "RATCHET_SOURCE_FEEDBACK_KEY"
kinds = ["signal"]

[feedback]
api = "https://feedback.internal.example"
```

```
ratchet feedback pull                          # new feedback since the cursor; pulling again makes no duplicates
ratchet intake serve --source feedback --listen 127.0.0.1:8787 --secret-env RATCHET_INTAKE_SECRET
```

A signal holds the item's opaque id, a `sha256:` digest of its text, and a summary written from its category and app
version, never the customer's words. The text stays in the feedback system.

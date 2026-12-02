# `ratchet-agent-command`

Any command-line agent as an agent plugin ([plugins](../../docs/plugins.md) §8a), configured entirely by
templates. Roles: `agent`. Not normative. This is how a team runs an agent nobody wrote a plugin for: the runner
treats it as it treats every other agent, and nothing outside its table names the agent it runs.

It reads the section named after the name it is installed under, so a team runs several, each its own agent:

```toml
[plugins]
agent-command = ""                                              # reads [agent-command]
second-opinion = ["ratchet-agent-command", "--name", "second-opinion"]   # reads [second-opinion]

[session.role.reviewer]
agents = ["agent-codex", "second-opinion"]    # in turn: the second is a second opinion
```

## Its table

```toml
[agent-command]
kind = "local"                    # "local": run in the session's multiplexer session; "hosted": handed over by commands
launch = ["my-agent", "--unattended", ["--settings", "{settings}"], "{prompt}"]
resume = ["my-agent", "--continue", "{prompt}"]   # optional; unset, a restart is a fresh launch
env = { MY_AGENT_SESSION = "{session}" }          # added to launch, resume and ask; values are templates
check = ["my-agent", "auth", "status"]            # optional: exit 0 is ready; unset, ready when launch's program is found
check_json = false                                # true: check's output is the answer, { ok, logged_in, why, limits }
usage = ["my-agent-usage", "{worktree}"]          # optional: prints { "input_tokens", "output_tokens", "cost" }
ask = ["my-agent", "--print"]                     # optional: a document task for a text role (below)
ask_stdin = true                                  # the prompt and the document on ask's standard input
asks = false                                      # true when the agent asks people itself (hosted)
check_timeout = 60                                # seconds for check and usage
ask_timeout = 3600
timeout = 300                                     # seconds for a hosted agent's commands

# kind = "hosted" only
status = ["my-agent", "status", "{handle}"]       # prints { "state", "question", "result", "why" } (§8a)
prompt = ["my-agent", "say", "{handle}", "{text}"]
stop = ["my-agent", "cancel", "{handle}"]
url = "https://agents.example/jobs/{handle}"      # when launch prints no url
```

**Templates.** `{name}` is replaced by the session's value of that name: `prompt`, `prompt_file`, `settings`,
`charter`, `memory`, `worktree`, `cwd`, `branch`, `session`, `role`, `item`, `run_dir`, every template value the
runner has (`issue`, `revision`, `push_ref`, ..., [ratchet-session](../session/README.md)), and `handle` (a string as
it is, anything else as JSON) and `text` for a hosted agent. An `ask` has `role`, `issue`, `prompt`, `input` (a file
holding only the document) and `resume`. An element whose names all have no value and that renders to nothing is
left out; an element that is itself a list is a group, kept whole only when every name in it has a value, so a flag
and its value come and go together. Every command is an argv, never a shell line.

| Method | Does |
| --- | --- |
| `describe` | `local` or `hosted`; `resume`, `usage`, and (hosted) `status`, `prompt`, `stop` true when their command is set |
| `check` | `check`'s exit (or, with `check_json`, its output, which may report `limits`); with no `check`, whether `launch`'s program is found |
| `launch`, `resume` | Local: the rendered argv and `env`. Hosted: runs the command, whose output is `{ "handle", "url" }` or a line that is the handle |
| `status` | Hosted: `status`'s output; local: `unknown`, so the runner watches the screen |
| `usage` | `usage`'s output, as JSON |
| `prompt`, `stop` | Hosted: runs the command |
| `ask` | `ask`, with `RATCHET_ROLE`, `RATCHET_ISSUE`, `RATCHET_INPUT` and, when asked again, `RATCHET_RESUME`: exit 0 is the answer (its output), 75 a handle to come back with, anything else a failure; as `[flow.agents]` commands |

## Examples

These are examples only; none is a default, and the plugin knows none of them.

**Claude Code**, from the flags `claude --help` documents (version installed where this was written). It has its own
plugin, `ratchet-agent-claude`, which also reads its transcripts for usage; this shows the same through templates:

```toml
[claude-by-command]
launch = ["claude", ["--settings", "{settings}"], ["--append-system-prompt-file", "{charter}"], "{prompt}"]
resume = ["claude", ["--settings", "{settings}"], "--continue", "{prompt}"]
ask = ["claude", "-p"]
check = ["claude", "--version"]
```

**Gemini CLI.** *A sketch*: it isn't installed where this was written, so the flags are from its public
documentation as recalled, not from its `--help`, and should be checked against `gemini --help` before use.

```toml
[gemini]
launch = ["gemini", "--approval-mode", "yolo", "--prompt-interactive", "{prompt}"]
resume = ["gemini", "--approval-mode", "yolo", "--resume", "latest", "--prompt-interactive", "{prompt}"]
ask = ["gemini", "--approval-mode", "default", "--prompt", "{prompt}"]   # the document on stdin
ask_stdin = true
check = ["gemini", "--version"]
```

**Antigravity**, or any agent that is an IDE first. *A sketch*: no command-line interface for it was installed or
documented where this was written. If it has one that starts a task from its arguments in a directory, it fits
`launch` as above; if it only takes work through its own service, it is a hosted agent, and `launch`, `status` and
`stop` are small scripts around that service's API:

```toml
[ide-agent]
kind = "hosted"
launch = ["./scripts/ide-agent", "start", "--repo", "{repo}", "--name", "{item}", "--prompt-file", "{prompt_file}"]
status = ["./scripts/ide-agent", "status", "{handle}"]    # prints {"state": "running"} ... {"state": "done", "result": {"branch": "..."}}
stop = ["./scripts/ide-agent", "cancel", "{handle}"]
```

**An agent of a workspace tool with no plugin** (a Notion agent, say) plugs in the same way: as a hosted command
agent whose scripts call that tool's API, or as its own plugin, modeled on `ratchet-agent-linear`. Either way it is
one more name in a role's `agents`.

Tests (`tests/commands.rs`) run the binary against shell scripts standing in for agents; nothing real runs.

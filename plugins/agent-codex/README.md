# `ratchet-agent-codex`

The Codex CLI as an agent plugin ([plugins](../../docs/plugins.md) §8a). Roles: `agent`. Not normative. One
implementation of the interface among any number: the session runner treats it as it treats every other agent,
and nothing outside this plugin names it. Installed under another name (`["ratchet-agent-codex", "--name", "x"]`)
it reads `[x]`, so two Codex profiles can share a role.

```toml
[plugins]
agent-codex = ""

[session.role.reviewer]
agents = ["agent-codex"]

[agent-codex]
command = "codex"                     # the binary, or a path
args = []                             # before everything else, on every start (templates): ["-m", "<model>"]
sandbox = "workspace-write"           # -s; "" leaves it out
approval = "never"                    # -a: nobody is there to approve; "" leaves it out
config = []                           # each a -c override (templates): ["sandbox_workspace_write.network_access=true"]
add_dirs = []                         # each an --add-dir (templates): ["{run_dir}"]
settings_args = []                    # how the session's settings file is given; Codex has no flag for one
charter_args = []                     # how its charter is given; empty: the prompt names the file (charter_prompt)
charter_prompt = "Before anything else, read {charter} and follow it: it is this session's charter."
launch_args = []                      # just before the prompt, on a launch
resume_args = ["resume", "{codex_session}"]   # [] turns resume off
ask_args = ["exec", "--sandbox", "read-only", "--skip-git-repo-check", "--ephemeral"]
ask_schema = true                     # --output-schema {text}; a path for a team's own; false for none
home = ""                             # CODEX_HOME; unset, $CODEX_HOME, else ~/.codex. Set, the session gets it too
login_args = ["login", "status"]
limits = "sessions"                   # "sessions", "app-server", "off", or a command printing JSON
app_server_args = ["app-server"]
limits_timeout = 20
stop_at_percent = 90                  # or { primary = 80, secondary = 95 }: new work waits past it
max_runs_per_day = 0                  # launches and asks this clone starts a day (UTC); 0, no cap
lookback_days = 7                     # how far back its session files are read
```

| Method | Does |
| --- | --- |
| `describe` | `local`; `resume` and `usage`; no `status`, so the runner watches the session's screen |
| `check` | `command --version`; `command login status` (exit 0, and no "not logged in"); the limits and the budget, as `limits: { exhausted, resets, why, windows, runs_today, max_runs_per_day, source }` |
| `launch` | `command args -s <sandbox> -a <approval> [-c ...] [--add-dir ...] settings_args charter_args launch_args <prompt>`: interactive, in the session. Counts a run |
| `resume` | `command args resume <id> <flags> <prompt>`, the id of the session Codex recorded in the worktree; with none recorded, a fresh launch with the first prompt and then the new one |
| `usage` | Tokens in (cached ones also apart) and out: each of the worktree's sessions' last total, summed |
| `ask` | `command args exec --sandbox read-only ... -C <repo> --output-schema <schema> -o <file> -`, the prompt and the document on stdin; the answer is the schema's `text`. Counts a run |

**What it reads.** Codex keeps a "rollout" file per session under `<home>/sessions/YYYY/MM/DD/rollout-*.jsonl`:
the first line's `session_meta` has the session's `id` and `cwd`, and `token_count` events carry
`info.total_token_usage` and `rate_limits` (`primary` and `secondary` windows: `used_percent`, `window_minutes`,
`resets_at`). The default `limits = "sessions"` takes the newest `rate_limits` recorded on this machine, by any
session, and counts a window whose reset has passed as unused. `limits = "app-server"` asks `codex app-server` over
stdio (`initialize`, `initialized`, `account/rateLimits/read`), which reads the account now without starting a
session. A source that can't be read says why (`limits.unread`) and keeps no work off the machine.

**The budget.** Past `stop_at_percent` of a window, or at `max_runs_per_day`, the check says `exhausted` with the
latest reset among what is spent, and the runner's gate `agent:agent-codex` defers work until then. The day's count
is kept with the core's `kv`, in this clone only.

**Unattended sandboxes.** `workspace-write` lets Codex write the worktree and nothing else, and has no network by
default: an author that pushes needs `config = ["sandbox_workspace_write.network_access=true"]`, and a session that
reports to its runner writes under `<git common dir>/ratchet/session/`, which `add_dirs` can name. Choose these per
team; the plugin sets nothing beyond the two flags.

Tests (`tests/codex.rs`) run the binary against `tests/fake_codex.py`, a stand-in for the CLI; nothing runs the real
one or reaches an account.

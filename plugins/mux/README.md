# `ratchet-mux`

Runs a command in a terminal multiplexer session a person can watch, attach to and type into, and exits with the
command's status ([plugins](../../docs/plugins.md) §12). Roles: `service`. Not normative. It signs nothing and
defines no kinds.

It is made for `[work.run]`: `ratchet work run` (or a work slot of `ratchet serve`) claims an item and runs
`ratchet mux run ... -- <the agent's command>`, which opens a session for it and blocks until the command ends,
so the claim's heartbeat and its outcome by exit status are as they would be for the command itself. Meanwhile
the agent's session is in the multiplexer the person already uses.

| Command | Does |
| --- | --- |
| `mux run --label <label> [--cwd <dir>] [--backend tmux\|rex\|herdr] [--worktree <rev>] [--keep] -- <command...>` | Opens a session called `<label>` running the command, waits for it, closes it, and exits with the command's status |
| `mux list [--json]` | The sessions this plugin started here: `running`, `kept` (open, its run ended) or `gone` (closed elsewhere), each checked against its backend |
| `mux attach <label> [--print]` | tmux: prints the command that attaches (a plugin has no terminal to attach). Rex and Herdr: brings the session forward, and prints the command |
| `mux close <label> [--force]` | Closes a session this plugin started, and removes its worktree; `--force` removes a worktree with changes too |
| `mux send <label> [--] <text...>` | Types a line into a session this plugin started, and presses Enter: a session runner's prompt again, an answer, a nudge |
| `mux show <label> [--json]` | Whether it is running, kept or gone, how many seconds its screen has stayed the same (`idle`), and Herdr's `agent_status` where it says one |

`send` and `show`, per backend: tmux `send-keys -t <%pane> -l <text>` then `send-keys -t <%pane> Enter`, and
`capture-pane -p -t <%pane>`; Rex `send -s <session> -b <block> <text>` then `send-key -s <session> -b <block>
enter`, and `capture -s <session> -b <block>`; Herdr `pane run <pane> <text>`, and `pane read <pane> --source
recent`, with `workspace get <workspace>` for its agent status. A line is one line (breaks become spaces), at most
4,000 characters, with no control characters. Idle time is the same on each: the screen's digest is compared with
the last look's, kept in `<label>.screen` beside the record.

## `[work.run]`, per backend

```toml
[plugins]
review = ""
work = ""
mux = ""

[mux]
backend = "tmux"          # or "rex" or "herdr"; unset, it's the multiplexer ratchet runs inside, else tmux
keep_failed = true        # keep a session whose command failed, for a person to look at

[work.run]
# tmux: a detached session; `tmux attach -t review-1a2b3c4d5e`, or `ratchet mux attach review-1a2b3c4d5e`
review = ["ratchet", "mux", "run", "--backend", "tmux", "--label", "review-{short}", "--worktree", "{revision}",
          "--", "my-agent", "review", "{proposal}", "--size", "{size}"]
# Rex: a session opened without taking focus, its first window named by the label
respond = ["ratchet", "mux", "run", "--backend", "rex", "--label", "respond-{short}",
           "--", "my-agent", "respond", "{proposal}", "--items", "{respond}"]
# Herdr: a workspace opened without taking focus
implement = ["ratchet", "mux", "run", "--backend", "herdr", "--label", "implement-{issue}",
             "--", "my-agent", "implement", "{issue}"]
```

A machine picks one backend in practice; `--backend` per action is shown so each line stands on its own.

- **The backend** is `--backend`, else `RATCHET_MUX_BACKEND`, else `[mux] backend`, else the multiplexer the
  environment is inside (`HERDR_ENV=1`: Herdr; `REX_BLOCK`, `REX_SESSION` or `REX_SERVER`: Rex; `TMUX`: tmux), else tmux if it's
  installed, else an error that says so.
- **Binaries** are `tmux`, `rex` and `herdr` on the `PATH`, or `[mux] tmux|rex|herdr = "<path>"`, or
  `RATCHET_MUX_TMUX`, `RATCHET_MUX_REX`, `RATCHET_MUX_HERDR`, which win. `[mux] tmux_socket` (or
  `RATCHET_MUX_TMUX_SOCKET`) puts sessions on a tmux server of their own (`tmux -L <name>`).
- **A label** is 1 to 100 letters, digits, `-`, `_`, `.` and `:`, starting with a letter or digit, so a label built
  from `{short}` or `{issue}` is checked again here.
- **A label is one session at a time.** `mux run` refuses a label whose earlier session is still open (kept), one
  another `mux run` is running, and one the backend has a session of that this plugin didn't start. It doesn't
  reuse a session: what ran there before is a person's to look at.

## What runs where

Each backend gets its arguments as separate arguments; nothing goes through a shell string. The session's
program is this plugin's own binary, `ratchet-mux --child <file>`, where the file (in the git dir, readable only by
its user, deleted as soon as it's read) holds the command, its directory and its environment. The child starts the
command with the session's terminal, so a person sees it and can type into it, waits, and writes down how it
ended. The command's environment is the one `mux run` was given, which the core has taken every key out of, and of
the session's only `TERM`, `COLORTERM`, `TERM_PROGRAM(_VERSION)` and the multiplexer's own `TMUX*`, `REX_*`,
`HERDR_*`: a multiplexer server started long ago with other variables hands the command nothing else.

| | tmux | Rex | Herdr |
| --- | --- | --- | --- |
| Open | `tmux new-session -d -s <label> -c <dir> -P -F '#{session_id} #{pane_id} #{session_name}' -- <child> \; set-option -w remain-on-exit on` | `rex new <label> -c <dir> --keep-open --window <label> --json -- <child>` | `herdr workspace create --cwd <dir> --label <label> --no-focus`, then `herdr pane run <pane> " '<ratchet-mux>' '--child' '<file>'"` |
| Wait | `tmux display-message -p -t <%pane> '#{pane_dead} #{pane_dead_status} #{pane_dead_signal}'`, every second | `rex wait <block> -s <session>`, then `rex block call process -s <session> -b <block>` | `herdr workspace get <workspace>`, every second |
| Close | `tmux kill-session -t <$id>` | `rex kill <full session id>` | `herdr workspace close <workspace>` |
| Attach | `tmux attach-session -t <$id>` (`switch-client` from inside the same tmux) | `rex focus <block> -s <session>` | `herdr workspace focus <workspace>` |

Every command after the first names the session by the ids the backend gave it: tmux's `$n` and `%n`, Rex's full
session and block ids (never a label, which `rex kill` also matches against other sessions' labels and id
suffixes), Herdr's workspace and pane ids. Before closing one, it checks that the id still carries its label. Herdr
has no way to start a workspace on a program, so its line is typed into the workspace's shell: it holds only this
plugin's path and the file's, each quoted, and is refused if either holds a quote or a control character. A tmux
pane and a Rex terminal stay after their program ends, and a Herdr workspace keeps its shell, so a kept session
still shows what ran.

## Exit status

| What happened | `mux run` exits with | It says |
| --- | --- | --- |
| The command exited | its code | `mux: <label>: exited with 3` |
| A signal ended it | 128 + the signal | `killed by signal 15 (exit 143)` |
| The session was closed before the command ended: a person closed it, or the multiplexer went away | 129, as a shell reports a command whose terminal hung up | `the session was closed before its command ended (exit 129)` |
| The command couldn't start, or the session didn't start it within `[mux] start_within` seconds (60; the child never read its file), after which the session is closed | 127 | `couldn't start <program>: ...`, or `the workspace didn't start its command within 60 s` |
| `mux run` itself refused (a label, a backend, a revision) | 1, from `ratchet` | the reason |

The child's own account decides. A person closing the session ends the child with it, so there is none, and the
backend no longer has the session; that is what tells it apart from an exit. If the child left no account but the
backend has one (tmux's dead pane, Rex's terminal), that is used. `ratchet` exits with the status because the
plugin answers with `exit_status`, which the core passes on ([plugins](../../docs/plugins.md) §2).

## Keeping sessions

A session is closed once its command ends, unless `--keep` is given, or the command failed and `[mux] keep_failed`
is true. A kept session holds its label until `mux close <label>`, so the work queue's next run of the same item
is refused rather than run beside it. A `mux run` that was itself stopped (Ctrl-C, or the core's timeout) leaves
its session open: `mux list` shows it `kept`, and `mux close` closes it.

## Worktrees

`--worktree <rev>` makes a git worktree of that revision, detached, at `<git dir>/ratchet/mux/worktrees/<label>`
(or under `[mux] worktrees`, relative to the repository), runs the session there (`--cwd` is then inside it), and
removes it after with `git worktree remove`, so one with changes is kept and said so; `mux close <label> --force`
removes it. A kept session keeps its worktree until it's closed. A revision is letters, digits and `-_./~^@{}`,
never starting with `-`.

## State

`<git dir>/ratchet/mux/`, the clone's own and never synced: `<label>.json` for each session it started (the
backend, its ids, the directory, the worktree, how it ended once kept), and `<label>.lock`, which a running
`mux run` holds. `mux list`, `attach` and `close` touch only labels with a record here, and only the session
under the record's ids and label.

## Tests

`crates/cli/tests/mux.rs` runs `ratchet mux` as `[work.run]` does, against fakes of tmux, Rex and Herdr that record
their arguments and run sessions as processes, so no test opens a session in a real multiplexer; one test uses a
real tmux on a server and socket directory of its own, killed at the end, and is skipped where tmux isn't
installed. `tests/describe.rs` covers the handshake and the child.

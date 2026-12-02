# `ratchet-agent-claude`

Claude Code as an agent plugin ([plugins](../../docs/plugins.md) §8a). Roles: `agent`. Not normative. One
implementation of the interface among any number: the session runner treats it as it treats every other agent,
and nothing outside this plugin names it.

```toml
[plugins]
agent-claude = ""

[session.role.author]
agents = ["agent-claude"]

[agent-claude]
command = "claude"                          # the binary, or a path
args = []                                   # before everything else, on every start
settings_flag = "--settings"                # how it is given the session's settings file; "" leaves it out
charter_flag = "--append-system-prompt-file"   # and the charter
resume_args = ["--continue"]                # what resumes a session in its worktree
ask_args = ["-p"]                           # a document task: the prompt and the document on stdin, the answer on stdout
check_command = []                          # exits 0 when logged in; unset, an API key or ~/.claude.json's account says
credentials = "~/.claude.json"
projects = "~/.claude/projects"             # where its transcripts are, for `usage`
```

| Method | Does |
| --- | --- |
| `describe` | `local`; `resume` and `usage`; no `status`, so the runner watches the session's screen |
| `check` | `command --version`, then `check_command`, an API key, or the credentials file's account |
| `launch` | `command args [settings_flag <settings>] [charter_flag <charter>] <prompt>`: interactive, in the session |
| `resume` | the same with `resume_args` before the prompt |
| `usage` | tokens in (with cache reads and writes) and out, summed from the transcripts of the session's directory |
| `ask` | `command args ask_args`, the prompt and the document on its standard input, its answer from its output |

Tests (`src/lib.rs`) cover the commands it builds and where it looks for transcripts; nothing runs the real binary.

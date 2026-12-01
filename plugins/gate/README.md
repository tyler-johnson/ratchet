# `ratchet-gate`

Named per-machine resources with a number of slots, which a process takes one of before it runs something heavy,
so a machine running many sessions at once never runs more browsers, stacks or agents than it can hold
([plugins](../../docs/plugins.md) §11). Roles: `service`. Not normative. It signs nothing and defines no kinds: its
state is the machine's, not the ledger's.

Two shapes of resource:

- **A gate**: a process holds a slot while it runs (`gate run`), or from `acquire` until `release`. A slot whose
  process is gone is free again the next time anyone looks.
- **A lease**: a heavier resource with an `up` command, as a running stack. `lease up` brings a slot up once and
  hands it out to every process that asks after (`share`, on by default); when nobody has used it for `idle`
  seconds it is brought down, its `down` and then each `cleanup` run with the slot's name in the environment.

## Commands

| Command | Does |
| --- | --- |
| `gate run <names> [--wait S] [--label L] [--cwd D] -- <command...>` | Takes a slot of each resource named (`browser` or `browser,stack`), runs the command with the slots' values in its environment, releases them, and exits with the command's status; exits 75 when one wouldn't open in time |
| `gate acquire <names> [--pid P] [--ttl S] [--wait S] [--label L] [--json]` | Takes the slots for a process (by default the one that ran `ratchet`, as the shell or script) and prints `<token> <value>` per slot; exits 75 when deferred |
| `gate release <token>...` | Releases slots by token |
| `gate check <names>` | Whether they would open now, and why not; exits 75 when not |
| `gate status [<name>] [--json]` | Every resource, its free slots and who holds each, freeing those whose holders are gone |
| `gate reap` | Brings down every lease idle past its time, or whose `up` or `down` was cut off |
| `lease up <name> [--new] [--wait S] [--json]` | The slot that is up, or one brought up now: `up`, then `ready` until it succeeds; `--new` brings up another |
| `lease run <name> [--wait S] -- <command...>` | Up as above, then runs the command as a user of the slot, so it isn't idle meanwhile |
| `lease down <name> [--slot S] [--force] [--forget]` | Brings slots down: `down`, then each `cleanup`. Refused while a live process uses one, unless `--force`; `--forget` frees the record and runs nothing |
| `lease touch <name> [--slot S]`, `lease status [<name>]` | Marks it used now; its slots, after bringing down what is idle |

**75 means "try later".** It is `EX_TEMPFAIL` from `sysexits.h`, and the only status these commands use for "a
resource wouldn't open in time". A runner treats it as deferral, never as a failure; `--wait 0` (the default)
fails fast, and `--wait S` (or the resource's `wait`) looks again every `poll_ms` for up to S seconds.

## Config

`[gate.<name>]` in `ratchet.toml`, and a local file of the same shape over it, key by key, for what differs per
machine: `RATCHET_GATE_FILE`, else `gate.toml` in the config directory (`RATCHET_CONFIG_DIR`, `%APPDATA%\ratchet`,
`$XDG_CONFIG_HOME/ratchet` or `~/.config/ratchet`). It is the machine's and never committed. The names, counts and
commands here are examples; a team picks its own.

```toml
[gate.browser]
slots = 2                          # how many at once on this machine; 1 by default
base = 9222                        # each slot's value: 9222, 9223 (or values = ["a", "b"]; else browser-1, browser-2)
memory = { max_percent = 85 }      # open only while memory use is at most this (or memory = 85)
keep_free = { browser = 1 }        # and only while one is left over (keep_free = 1 is its own pool)
when = ["scripts/display-ready"]   # and only while this succeeds, within when_timeout seconds (30)
wait = 0                           # seconds a take waits by default; 0 fails fast
poll_ms = 1000

[gate.agent]
slots = 4
keep_free = { stack = 1 }          # a pool kept free can be another resource's

[gate.stack]                       # a lease: it has `up`
values = ["alpha", "beta"]         # the pool of slot names, as a stack's slug
up = ["scripts/stack", "up"]       # RATCHET_LEASE_SLOT=alpha, RATCHET_LEASE_DIR=<where it was asked from>
ready = ["scripts/stack", "health"]   # polled every ready_every_ms (2000) for up to ready_timeout seconds (600)
down = ["scripts/stack", "down"]
cleanup = [["scripts/stack", "drop-databases"], ["scripts/stack", "drop-volumes"]]
idle = 3600                        # brought down after an hour unused; 0 never
share = true                       # `lease up` hands out the slot that is up
up_timeout = 1800                  # for each of up, down and cleanup
```

The memory reading is the command's first number when `memory.command` is set, else Linux's `/proc/meminfo` (100
less `MemAvailable` of `MemTotal`), else macOS's `kern.memorystatus_level` (100 less what's free). Where none can
be read the gate stays closed and says so, since a condition it can't check isn't met.

Commands are lists of arguments; nothing goes through a shell. A relative program with a separator, as
`scripts/stack`, is found from the repository's root, where commands run (a lease's from the directory it was
brought up from). Each gets the environment `ratchet` was given, which the core has taken every key out of, and:

| Variable | Is |
| --- | --- |
| `RATCHET_GATE_<NAME>_VALUE`, `RATCHET_GATE_<NAME>_SLOT` | A held gate slot's value and number (from 1), for the command `gate run` runs; with one resource also `RATCHET_GATE_VALUE` and `RATCHET_GATE_SLOT` |
| `RATCHET_LEASE_<NAME>_VALUE`, `RATCHET_LEASE_<NAME>_SLOT` | The same for a lease, for the command `lease run` runs |
| `RATCHET_LEASE_NAME`, `RATCHET_LEASE_SLOT`, `RATCHET_LEASE_INDEX`, `RATCHET_LEASE_DIR` | For a lease's own `up`, `ready`, `down` and `cleanup`: the slot's name, so a cleanup drops that slot's databases or volumes and no other's |
| `RATCHET_GATE_NAME` | The resource, for `when` |

## State, and what holds a slot

One directory per machine, shared by every clone and worktree: `RATCHET_GATE_DIR`, else `[gate] dir`, else the
user's state directory (`$XDG_STATE_HOME`, `~/.local/state` or `%LOCALAPPDATA%`) under `ratchet/gate`. Each
resource has a lock (an OS file lock, released by a process that dies) and one small JSON file per held slot.

- A gate slot names its process and the time the OS says that process started (`ps -o lstart=`), so a slot isn't
  kept by another process given the same id later; `--ttl` frees it at a time whatever holds it, for a script that
  can't name a process. A take, a `check` and a `status` free the slots whose holders are gone; `status` says which.
- A lease slot is `starting`, `up`, `stopping` or `failed`. A `starting` or `stopping` slot whose process is gone is
  brought down by the next `reap`; one whose `down` or a `cleanup` failed stays `failed`, with why, until `lease
  down` succeeds or `--forget` drops it. Its users are processes; dead ones are pruned before idleness is judged.
- Expiry is noticed by whoever looks: every `lease` command and `gate reap`, and a runner calling `lease::reap`
  between its runs. A machine with no runner can run `ratchet gate reap` from its scheduler.

## For a runner

From Rust (a session runner, `ratchet-live`):

```rust
let section = p.ask("query", json!({ "plugin": "gate", "method": "config" }))?["section"].clone();
let gates = ratchet_gate::Config::load(&section, &p.env, &repo_root)?;
match ratchet_gate::slots::try_take(&gates, &["browser".into()], &slots::Who::me("review 1a2b3c"))? {
    slots::Taken::Held(guard) => { /* run with guard.env(); dropping the guard releases */ }
    slots::Taken::Deferred(why) => { /* defer the item; `why` says which resource and what */ }
}
// Leases: lease::up(&gates, "stack", &opts, &mut say)? gives Upped::Up { hold, .. } or Upped::Deferred(why);
// lease::using(&gates, &hold)? marks this process a user until dropped; lease::reap(&gates, &mut say)? between runs.
```

`slots::take` waits up to a duration, saying every minute that it still waits. From a shell, `ratchet gate run`
and `ratchet lease run` wrap a command, and `gate acquire`, `gate check` and `gate release` work for a script
that runs several commands under one slot; all of them exit 75 to defer. The query `status` answers
`gate status --json`.

## Tests

`tests/gates.rs` runs the library on a temp directory with stand-in commands that are shell scripts there: values
per slot, deferral with who holds what, a wait that gives up, a dead holder's slot reclaimed and a hold past its
time freed, release by token, a command, memory and a pool kept free each holding a gate closed with why, two
resources taken as one, the local file's counts, and a lease brought up once, shared, used, kept while in use,
brought down when idle with its cleanup told the slot's name, and brought down again when its `up` fails.
`crates/cli/tests/live.rs` runs `gate run`, `acquire`, `check` and `release` through `ratchet`, with their exit
statuses.

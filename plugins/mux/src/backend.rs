//! The three multiplexers, as the commands this plugin runs of each. Every argument is its own: a label,
//! a directory and the child's path go to the backend as separate arguments, never through a shell. The
//! one place a backend takes text a shell reads is Herdr's `pane run`, which types a line into the
//! workspace's shell; that line holds only this plugin's own path and its run file's, each quoted, and
//! either is refused if it holds a quote or a control character.
//!
//! A session is named by the ids the backend gave it when it was opened, and every command after that
//! names it by those: tmux's `$n` and `%n`, Rex's full session and block ids (never a label, which
//! `rex kill` would also match against other sessions' labels and id suffixes), Herdr's workspace and
//! pane ids. Before closing one the plugin checks that the id still carries the label it opened.

use client::{Error, Result};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};

/// A multiplexer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// tmux: a session, detached.
    Tmux,
    /// Rex: a session, opened without taking focus.
    Rex,
    /// Herdr: a workspace, opened without taking focus.
    Herdr,
}

impl Kind {
    /// Every backend.
    pub const ALL: [Kind; 3] = [Kind::Tmux, Kind::Rex, Kind::Herdr];

    /// Its name, as `--backend` and `[mux] backend` take it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Tmux => "tmux",
            Kind::Rex => "rex",
            Kind::Herdr => "herdr",
        }
    }

    /// The backend of a name.
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == s)
    }

    /// The variable naming its binary, which overrides `[mux] <name>`.
    pub fn bin_var(self) -> &'static str {
        match self {
            Kind::Tmux => "RATCHET_MUX_TMUX",
            Kind::Rex => "RATCHET_MUX_REX",
            Kind::Herdr => "RATCHET_MUX_HERDR",
        }
    }

    /// What the multiplexer calls a session.
    pub fn noun(self) -> &'static str {
        match self {
            Kind::Tmux | Kind::Rex => "session",
            Kind::Herdr => "workspace",
        }
    }
}

/// A session as its backend knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// The label it was opened with, as the backend shows it.
    pub name: String,
    /// tmux's `$n`, Rex's full session id, Herdr's workspace id.
    pub id: String,
    /// Where the command runs: tmux's pane `%n`, Rex's block id, Herdr's pane id.
    pub pane: String,
}

/// What a look at a running session found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    /// The command, or the child running it, is still going.
    Running,
    /// The session, or the pane the command ran in, is gone.
    Gone,
    /// The child ended, and the backend says how.
    Ended {
        /// Its exit code.
        code: Option<i32>,
        /// The signal that ended it.
        signal: Option<i32>,
    },
}

/// A backend, with the binary to run and the environment to run it in.
#[derive(Clone, Debug)]
pub struct Backend {
    /// Which.
    pub kind: Kind,
    /// Its binary: a name on the `PATH`, or a path.
    pub bin: String,
    /// tmux only: a server socket name of its own (`tmux -L`).
    pub socket: Option<String>,
    /// The environment it runs in.
    pub env: BTreeMap<String, String>,
}

/// A word a shell reads as itself: as it is when it's made of safe characters, else single-quoted.
pub fn quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '-' | '_' | '.' | '/' | ':' | '%' | '=' | '@' | ',' | '+')
        })
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// A command line a person can paste.
pub fn shell_line(argv: &[String]) -> String {
    argv.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")
}

fn s<'a>(v: &'a Json, path: &str) -> &'a str {
    v.pointer(path).and_then(Json::as_str).unwrap_or("")
}

fn owned(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_string()).collect()
}

impl Backend {
    /// The binary and, for tmux, its socket, then `args`.
    fn argv(&self, args: Vec<String>) -> Vec<String> {
        let mut v = vec![self.bin.clone()];
        if self.kind == Kind::Tmux
            && let Some(sock) = &self.socket
        {
            v.extend(owned(&["-L", sock]));
        }
        v.extend(args);
        v
    }

    /// Lists sessions: `tmux list-sessions -F '#{session_id} #{session_name}'`, `rex ls --json`,
    /// `herdr workspace list`.
    pub fn list_argv(&self) -> Vec<String> {
        self.argv(match self.kind {
            Kind::Tmux => owned(&["list-sessions", "-F", "#{session_id} #{session_name}"]),
            Kind::Rex => owned(&["ls", "--json"]),
            Kind::Herdr => owned(&["workspace", "list"]),
        })
    }

    /// Opens a session running `child`. tmux keeps the pane once its program ends (`remain-on-exit`),
    /// and Rex the terminal (`--keep-open`), so a session kept for a person still shows what ran; Herdr
    /// keeps the workspace's shell. Herdr's command is typed by [`Backend::herdr_run_argv`] after.
    pub fn open_argv(&self, label: &str, cwd: &str, child: &[String]) -> Vec<String> {
        let mut args = match self.kind {
            Kind::Tmux => owned(&[
                "new-session",
                "-d",
                "-s",
                label,
                "-c",
                cwd,
                "-P",
                "-F",
                "#{session_id} #{pane_id} #{session_name}",
                "--",
            ]),
            Kind::Rex => owned(&[
                "new",
                label,
                "-c",
                cwd,
                "--keep-open",
                "--window",
                label,
                "--json",
                "--",
            ]),
            Kind::Herdr => owned(&[
                "workspace",
                "create",
                "--cwd",
                cwd,
                "--label",
                label,
                "--no-focus",
            ]),
        };
        if self.kind != Kind::Herdr {
            args.extend(child.iter().cloned());
        }
        if self.kind == Kind::Tmux {
            args.extend(owned(&[";", "set-option", "-w", "remain-on-exit", "on"]));
        }
        self.argv(args)
    }

    /// Herdr: types the child's command line into the new workspace's shell, `herdr pane run <pane>
    /// <line>`. A leading space keeps it out of the shell's history where the shell is set up so.
    pub fn herdr_run_argv(&self, pane: &str, child: &[String]) -> Result<Vec<String>> {
        let mut line = String::new();
        for a in child {
            if a.contains('\'') || a.chars().any(char::is_control) {
                return Err(Error::new(format!(
                    "can't type `{a}` into a Herdr shell safely: it holds a quote or a control character"
                )));
            }
            line.push(' ');
            line.push_str(&format!("'{a}'"));
        }
        Ok(self.argv(vec!["pane".into(), "run".into(), pane.to_string(), line]))
    }

    /// What says whether the command still runs: tmux's pane state, Rex's terminal process, Herdr's
    /// workspace.
    pub fn probe_argv(&self, s: &Session) -> Vec<String> {
        self.argv(match self.kind {
            Kind::Tmux => owned(&[
                "display-message",
                "-p",
                "-t",
                &s.pane,
                "#{pane_dead} #{pane_dead_status} #{pane_dead_signal}",
            ]),
            Kind::Rex => owned(&["block", "call", "process", "-s", &s.id, "-b", &s.pane]),
            Kind::Herdr => owned(&["workspace", "get", &s.id]),
        })
    }

    /// Rex only: blocks until the terminal's child exits, `rex wait <block> -s <session>`.
    pub fn wait_argv(&self, s: &Session) -> Option<Vec<String>> {
        (self.kind == Kind::Rex).then(|| self.argv(owned(&["wait", &s.pane, "-s", &s.id])))
    }

    /// Closes a session by its id: `tmux kill-session -t $n`, `rex kill <session id>`, `herdr workspace
    /// close <workspace id>`.
    pub fn close_argv(&self, s: &Session) -> Vec<String> {
        self.argv(match self.kind {
            Kind::Tmux => owned(&["kill-session", "-t", &s.id]),
            Kind::Rex => owned(&["kill", &s.id]),
            Kind::Herdr => owned(&["workspace", "close", &s.id]),
        })
    }

    /// How a person gets to it: `tmux attach-session -t $n` (or `switch-client` from inside the same
    /// tmux), `rex focus <block> -s <session>`, `herdr workspace focus <workspace id>`.
    pub fn attach_argv(&self, s: &Session) -> Vec<String> {
        self.argv(match self.kind {
            Kind::Tmux if self.socket.is_none() && self.env.contains_key("TMUX") => {
                owned(&["switch-client", "-t", &s.id])
            }
            Kind::Tmux => owned(&["attach-session", "-t", &s.id]),
            Kind::Rex => owned(&["focus", &s.pane, "-s", &s.id]),
            Kind::Herdr => owned(&["workspace", "focus", &s.id]),
        })
    }

    fn command(&self, argv: &[String]) -> Result<Command> {
        let (program, args) = argv.split_first().ok_or_else(|| Error::new("no command"))?;
        let mut c = Command::new(program);
        c.args(args)
            .env_clear()
            .envs(&self.env)
            .stdin(Stdio::null());
        Ok(c)
    }

    pub(crate) fn exec(&self, argv: &[String]) -> Result<Output> {
        self.command(argv)?
            .output()
            .map_err(|e| Error::new(format!("can't run {}: {e}", self.bin)))
    }

    pub(crate) fn exec_ok(&self, argv: &[String]) -> Result<String> {
        let out = self.exec(argv)?;
        if !out.status.success() {
            return Err(Error::new(format!(
                "`{}` failed: {}",
                shell_line(argv),
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub(crate) fn json(&self, argv: &[String]) -> Result<Json> {
        let text = self.exec_ok(argv)?;
        serde_json::from_str(text.trim()).map_err(|e| {
            Error::new(format!(
                "`{}` answered something that isn't JSON: {e}",
                shell_line(argv)
            ))
        })
    }

    /// The sessions the backend has, by label and id.
    pub fn sessions(&self) -> Result<Vec<Session>> {
        let argv = self.list_argv();
        match self.kind {
            Kind::Tmux => {
                let out = self.exec(&argv)?;
                // No server running is no sessions.
                if !out.status.success() {
                    return Ok(Vec::new());
                }
                Ok(String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter_map(|l| l.split_once(' '))
                    .map(|(id, name)| Session {
                        name: name.to_string(),
                        id: id.to_string(),
                        pane: String::new(),
                    })
                    .collect())
            }
            Kind::Rex => {
                let j = self.json(&argv)?;
                Ok(j.get("sessions")
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|x| Session {
                                name: s(x, "/label").to_string(),
                                id: s(x, "/session_id").to_string(),
                                pane: String::new(),
                            })
                            .collect()
                    })
                    .unwrap_or_default())
            }
            Kind::Herdr => {
                let j = self.json(&argv)?;
                Ok(j.pointer("/result/workspaces")
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|x| Session {
                                name: s(x, "/label").to_string(),
                                id: s(x, "/workspace_id").to_string(),
                                pane: String::new(),
                            })
                            .collect()
                    })
                    .unwrap_or_default())
            }
        }
    }

    /// A session with this label, whoever started it.
    pub fn find(&self, label: &str) -> Result<Option<Session>> {
        Ok(self.sessions()?.into_iter().find(|x| x.name == label))
    }

    /// Opens a session with this label in `cwd`, running `child`.
    pub fn open(&self, label: &str, cwd: &Path, child: &[String]) -> Result<Session> {
        let cwd = cwd.to_string_lossy().into_owned();
        let argv = self.open_argv(label, &cwd, child);
        if self.kind == Kind::Tmux
            && let Some(bad) = argv
                .iter()
                .filter(|a| a.as_str() != ";")
                .find(|a| a.ends_with(';'))
        {
            // tmux reads an argument ending in `;` as the end of a command.
            return Err(Error::new(format!(
                "can't hand tmux `{bad}`: it ends in `;`"
            )));
        }
        match self.kind {
            Kind::Tmux => {
                let out = self.exec_ok(&argv)?;
                let line = out.lines().next().unwrap_or("").trim();
                let mut parts = line.splitn(3, ' ');
                let (id, pane, name) = (
                    parts.next().unwrap_or(""),
                    parts.next().unwrap_or(""),
                    parts.next().unwrap_or(""),
                );
                if !id.starts_with('$') || !pane.starts_with('%') {
                    return Err(Error::new(format!(
                        "tmux opened `{label}` but said `{line}`, not its ids"
                    )));
                }
                Ok(Session {
                    name: name.to_string(),
                    id: id.to_string(),
                    pane: pane.to_string(),
                })
            }
            Kind::Rex => {
                let j = self.json(&argv)?;
                let id = s(&j, "/session_id");
                let block = s(&j, "/initial_windows/0/block_ids/0");
                if id.is_empty() || block.is_empty() {
                    return Err(Error::new(format!(
                        "rex opened `{label}` but didn't give its session and block ids: {j}"
                    )));
                }
                Ok(Session {
                    name: label.to_string(),
                    id: id.to_string(),
                    pane: block.to_string(),
                })
            }
            Kind::Herdr => {
                let j = self.json(&argv)?;
                let session = Session {
                    name: label.to_string(),
                    id: s(&j, "/result/workspace/workspace_id").to_string(),
                    pane: s(&j, "/result/root_pane/pane_id").to_string(),
                };
                if session.id.is_empty() || session.pane.is_empty() {
                    return Err(Error::new(format!(
                        "herdr opened `{label}` but didn't give its workspace and pane ids: {j}"
                    )));
                }
                let typed = self
                    .herdr_run_argv(&session.pane, child)
                    .and_then(|run| self.exec_ok(&run));
                if let Err(e) = typed {
                    let _ = self.exec(&self.close_argv(&session));
                    return Err(e);
                }
                Ok(session)
            }
        }
    }

    /// Whether the backend still has this session under the id it gave and the label it was opened
    /// with: what makes it this plugin's to close.
    pub fn ours(&self, s: &Session) -> Result<bool> {
        if s.id.is_empty() {
            return Ok(false);
        }
        match self.kind {
            Kind::Tmux => {
                let out = self.exec(&self.argv(owned(&[
                    "display-message",
                    "-p",
                    "-t",
                    &s.id,
                    "#{session_name}",
                ])))?;
                Ok(out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == s.name)
            }
            Kind::Rex | Kind::Herdr => Ok(self
                .sessions()?
                .iter()
                .any(|x| x.id == s.id && x.name == s.name)),
        }
    }

    /// Whether the command still runs.
    pub fn probe(&self, sess: &Session) -> Result<Probe> {
        let argv = self.probe_argv(sess);
        let out = self.exec(&argv)?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        match self.kind {
            Kind::Tmux => {
                if !out.status.success() {
                    return Ok(Probe::Gone);
                }
                let mut parts = text.trim_end_matches('\n').split(' ');
                let dead = parts.next().unwrap_or("");
                let code = parts.next().and_then(|c| c.parse().ok());
                let signal = parts.next().and_then(|c| c.parse().ok());
                Ok(if dead == "1" {
                    Probe::Ended { code, signal }
                } else {
                    Probe::Running
                })
            }
            Kind::Rex => {
                if !out.status.success() {
                    // The block is gone; whether the session is decides what that means.
                    return if self.sessions()?.iter().any(|x| x.id == sess.id) {
                        Err(Error::new(format!(
                            "rex can't say how block {} runs: {}",
                            sess.pane,
                            String::from_utf8_lossy(&out.stderr).trim()
                        )))
                    } else {
                        Ok(Probe::Gone)
                    };
                }
                let j: Json = serde_json::from_str(text.trim()).unwrap_or(Json::Null);
                let Some(last) = j.get("last_exit").filter(|l| !l.is_null()) else {
                    return Ok(Probe::Running);
                };
                let code = last
                    .get("exit_code")
                    .and_then(Json::as_i64)
                    .and_then(|c| i32::try_from(c).ok());
                Ok(match code {
                    Some(c) if c >= 0 => Probe::Ended {
                        code: Some(c),
                        signal: None,
                    },
                    _ => Probe::Ended {
                        code: None,
                        signal: rex_signal(s(last, "/error")),
                    },
                })
            }
            Kind::Herdr => Ok(if out.status.success() {
                Probe::Running
            } else {
                Probe::Gone
            }),
        }
    }

    /// Rex only: starts `rex wait` for the terminal's child, which ends when it does.
    pub fn spawn_wait(&self, s: &Session) -> Result<Option<Child>> {
        let Some(argv) = self.wait_argv(s) else {
            return Ok(None);
        };
        let child = self
            .command(&argv)?
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| Error::new(format!("can't run {}: {e}", self.bin)))?;
        Ok(Some(child))
    }

    /// Closes a session, if it is still this one: the id it was given and the label it was opened with.
    /// Says whether it closed it.
    pub fn close(&self, s: &Session) -> Result<bool> {
        if !self.ours(s)? {
            return Ok(false);
        }
        self.exec_ok(&self.close_argv(s))?;
        Ok(true)
    }

    /// Runs the attach command, for a backend that needs no terminal of its own to do it (Rex, Herdr).
    pub fn focus(&self, s: &Session) -> Result<()> {
        self.exec_ok(&self.attach_argv(s)).map(|_| ())
    }
}

/// The signal Rex names in a terminal's `last_exit.error`, as `signal: killed`.
fn rex_signal(error: &str) -> Option<i32> {
    let name = error.rsplit(": ").next().unwrap_or("").trim();
    Some(match name {
        "hangup" => 1,
        "interrupt" => 2,
        "quit" => 3,
        "killed" => 9,
        "terminated" => 15,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    fn b(kind: Kind, socket: Option<&str>) -> Backend {
        Backend {
            kind,
            bin: kind.name().into(),
            socket: socket.map(str::to_string),
            env: BTreeMap::new(),
        }
    }

    fn sess() -> Session {
        Session {
            name: "review-1a2b".into(),
            id: "ID".into(),
            pane: "PANE".into(),
        }
    }

    fn strs(v: &[&str]) -> Vec<String> {
        owned(v)
    }

    #[test]
    fn each_backend_gets_its_own_arguments() {
        let child = strs(&["/bin/ratchet-mux", "--child", "/g/review-1a2b.run"]);
        assert_eq!(
            b(Kind::Tmux, Some("priv")).open_argv("review-1a2b", "/w", &child),
            strs(&[
                "tmux",
                "-L",
                "priv",
                "new-session",
                "-d",
                "-s",
                "review-1a2b",
                "-c",
                "/w",
                "-P",
                "-F",
                "#{session_id} #{pane_id} #{session_name}",
                "--",
                "/bin/ratchet-mux",
                "--child",
                "/g/review-1a2b.run",
                ";",
                "set-option",
                "-w",
                "remain-on-exit",
                "on"
            ])
        );
        assert_eq!(
            b(Kind::Rex, None).open_argv("review-1a2b", "/w", &child),
            strs(&[
                "rex",
                "new",
                "review-1a2b",
                "-c",
                "/w",
                "--keep-open",
                "--window",
                "review-1a2b",
                "--json",
                "--",
                "/bin/ratchet-mux",
                "--child",
                "/g/review-1a2b.run"
            ])
        );
        assert_eq!(
            b(Kind::Herdr, None).open_argv("review-1a2b", "/w", &child),
            strs(&[
                "herdr",
                "workspace",
                "create",
                "--cwd",
                "/w",
                "--label",
                "review-1a2b",
                "--no-focus"
            ])
        );
        assert_eq!(
            b(Kind::Herdr, None)
                .herdr_run_argv("w2:p1", &child)
                .unwrap(),
            strs(&[
                "herdr",
                "pane",
                "run",
                "w2:p1",
                " '/bin/ratchet-mux' '--child' '/g/review-1a2b.run'"
            ])
        );
        assert!(
            b(Kind::Herdr, None)
                .herdr_run_argv("w2:p1", &strs(&["/it's/here"]))
                .is_err()
        );
        let s = sess();
        assert_eq!(
            b(Kind::Rex, None).close_argv(&s),
            strs(&["rex", "kill", "ID"])
        );
        assert_eq!(
            b(Kind::Rex, None).wait_argv(&s).unwrap(),
            strs(&["rex", "wait", "PANE", "-s", "ID"])
        );
        assert_eq!(
            b(Kind::Tmux, None).close_argv(&s),
            strs(&["tmux", "kill-session", "-t", "ID"])
        );
        assert_eq!(
            b(Kind::Herdr, None).attach_argv(&s),
            strs(&["herdr", "workspace", "focus", "ID"])
        );
        let mut inside = b(Kind::Tmux, None);
        inside
            .env
            .insert("TMUX".into(), "/tmp/tmux-1/default,1,0".into());
        assert_eq!(
            inside.attach_argv(&s),
            strs(&["tmux", "switch-client", "-t", "ID"])
        );
        assert_eq!(
            b(Kind::Tmux, Some("priv")).attach_argv(&s),
            strs(&["tmux", "-L", "priv", "attach-session", "-t", "ID"])
        );
    }

    #[test]
    fn printed_commands_paste_back_as_the_same_words() {
        assert_eq!(
            shell_line(&strs(&["tmux", "attach-session", "-t", "$3", "it's"])),
            "tmux attach-session -t '$3' 'it'\\''s'"
        );
        assert_eq!(rex_signal("signal: killed"), Some(9));
        assert_eq!(rex_signal("exit status 1"), None);
    }
}

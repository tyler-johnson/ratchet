//! Running plugins: finding them, starting them, and the lines between core and plugin. A plugin runs as
//! a process, or for tests in a thread of this one, with the same messages either way.

use crate::plugin::Io;
use crate::{Error, Result};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

/// The core's end of a conversation with a plugin.
pub trait Conn {
    /// Writes one message.
    fn send(&mut self, msg: &Json) -> Result<()>;
    /// Reads one message, or none when the plugin has ended.
    fn recv(&mut self, timeout: Duration) -> Result<Option<Json>>;
}

/// Starts plugins.
pub trait Launcher {
    /// Starts plugin `name`, by `argv` if it was found, with this environment and directory.
    fn open(
        &self,
        name: &str,
        argv: Option<&[String]>,
        env: &BTreeMap<String, String>,
        cwd: &Path,
    ) -> Result<Box<dyn Conn>>;
    /// Whether it can start `name` without finding it.
    fn has(&self, _name: &str) -> bool {
        false
    }
}

/// Finds `ratchet-<name>` on a `PATH`.
pub fn on_path(name: &str, path: Option<&str>) -> Option<PathBuf> {
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let path = path?;
    let sep = if cfg!(windows) { ';' } else { ':' };
    path.split(sep)
        .filter(|d| !d.is_empty())
        .map(|d| Path::new(d).join(format!("ratchet-{name}{exe}")))
        .find(|p| p.is_file())
}

/// Every `ratchet-<name>` on a `PATH`, by name.
pub fn all_on_path(path: Option<&str>) -> Vec<(String, PathBuf)> {
    let sep = if cfg!(windows) { ';' } else { ':' };
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for dir in path
        .unwrap_or_default()
        .split(sep)
        .filter(|d| !d.is_empty())
    {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for e in entries.flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            let stem = file.strip_suffix(".exe").unwrap_or(&file);
            if let Some(name) = stem.strip_prefix("ratchet-")
                && !name.is_empty()
                && !name.contains('.')
                && !out.iter().any(|(n, _)| n == name)
            {
                out.push((name.to_string(), e.path()));
            }
        }
    }
    out.sort();
    out
}

/// Plugins as processes.
#[derive(Default)]
pub struct Processes;

struct ProcessConn {
    name: String,
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<std::io::Result<String>>,
}

impl Launcher for Processes {
    fn open(
        &self,
        name: &str,
        argv: Option<&[String]>,
        env: &BTreeMap<String, String>,
        cwd: &Path,
    ) -> Result<Box<dyn Conn>> {
        let argv = argv.ok_or_else(|| {
            Error::new(format!(
                "no plugin `{name}`: install `ratchet-{name}` on the PATH, or name it in [plugins] of ratchet.toml"
            ))
        })?;
        let (program, args) = argv
            .split_first()
            .ok_or_else(|| Error::new(format!("plugin `{name}` has an empty command")))?;
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .env_clear()
            .envs(env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| Error::new(format!("can't start plugin `{name}` ({program}): {e}")))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::new("no plugin stdout"))?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Box::new(ProcessConn {
            name: name.to_string(),
            stdin: child.stdin.take(),
            child,
            lines: rx,
        }))
    }
}

impl Conn for ProcessConn {
    fn send(&mut self, msg: &Json) -> Result<()> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| Error::new(format!("plugin `{}` has closed its input", self.name)))?;
        writeln!(stdin, "{msg}")
            .and_then(|()| stdin.flush())
            .map_err(|e| Error::new(format!("plugin `{}` stopped reading: {e}", self.name)))
    }

    fn recv(&mut self, timeout: Duration) -> Result<Option<Json>> {
        loop {
            match self.lines.recv_timeout(timeout) {
                Ok(Ok(line)) if line.trim().is_empty() => continue,
                Ok(Ok(line)) => {
                    return serde_json::from_str(&line).map(Some).map_err(|e| {
                        Error::new(format!(
                            "plugin `{}` wrote a line that isn't a protocol message ({e}): {}",
                            self.name,
                            line.chars().take(200).collect::<String>()
                        ))
                    });
                }
                Ok(Err(e)) => {
                    return Err(Error::new(format!("reading plugin `{}`: {e}", self.name)));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let _ = self.child.wait();
                    return Ok(None);
                }
                Err(RecvTimeoutError::Timeout) => {
                    let _ = self.child.kill();
                    return Err(Error::new(format!(
                        "plugin `{}` said nothing for {}s, and was stopped (RATCHET_PLUGIN_TIMEOUT)",
                        self.name,
                        timeout.as_secs()
                    )));
                }
            }
        }
    }
}

impl Drop for ProcessConn {
    fn drop(&mut self) {
        self.stdin.take();
        let _ = self.child.wait();
    }
}

/// A plugin served by a function in this process: the same messages, over channels.
pub type Serve = Arc<dyn Fn(&mut dyn Io, &BTreeMap<String, String>) + Send + Sync>;

/// Plugins in this process by name, and processes for the rest. For tests.
pub struct InProcess {
    served: BTreeMap<String, Serve>,
    rest: Processes,
}

impl InProcess {
    /// None served yet.
    pub fn new() -> Self {
        InProcess {
            served: BTreeMap::new(),
            rest: Processes,
        }
    }

    /// Serves plugin `name` with a function.
    pub fn serve(mut self, name: &str, f: Serve) -> Self {
        self.served.insert(name.to_string(), f);
        self
    }
}

impl Default for InProcess {
    fn default() -> Self {
        Self::new()
    }
}

struct ChannelIo {
    rx: Receiver<Json>,
    tx: Sender<Json>,
}

impl Io for ChannelIo {
    fn send(&mut self, msg: &Json) -> Result<()> {
        self.tx
            .send(msg.clone())
            .map_err(|_| Error::new("the core has gone"))
    }
    fn recv(&mut self) -> Result<Option<Json>> {
        Ok(self.rx.recv().ok())
    }
}

struct ChannelConn {
    name: String,
    tx: Option<Sender<Json>>,
    rx: Receiver<Json>,
}

impl Conn for ChannelConn {
    fn send(&mut self, msg: &Json) -> Result<()> {
        self.tx
            .as_ref()
            .and_then(|t| t.send(msg.clone()).ok())
            .ok_or_else(|| Error::new(format!("plugin `{}` has ended", self.name)))
    }
    fn recv(&mut self, timeout: Duration) -> Result<Option<Json>> {
        match self.rx.recv_timeout(timeout) {
            Ok(m) => Ok(Some(m)),
            Err(RecvTimeoutError::Disconnected) => Ok(None),
            Err(RecvTimeoutError::Timeout) => {
                Err(Error::new(format!("plugin `{}` timed out", self.name)))
            }
        }
    }
}

impl Launcher for InProcess {
    fn open(
        &self,
        name: &str,
        argv: Option<&[String]>,
        env: &BTreeMap<String, String>,
        cwd: &Path,
    ) -> Result<Box<dyn Conn>> {
        let Some(f) = self.served.get(name).cloned() else {
            return self.rest.open(name, argv, env, cwd);
        };
        let (to_plugin, plugin_rx) = mpsc::channel();
        let (plugin_tx, from_plugin) = mpsc::channel();
        let env = env.clone();
        std::thread::spawn(move || {
            let mut io = ChannelIo {
                rx: plugin_rx,
                tx: plugin_tx,
            };
            f(&mut io, &env);
        });
        Ok(Box::new(ChannelConn {
            name: name.to_string(),
            tx: Some(to_plugin),
            rx: from_plugin,
        }))
    }

    fn has(&self, name: &str) -> bool {
        self.served.contains_key(name)
    }
}

//! Running a configured command: an argv (never a shell line), with the plugin's environment and some
//! more, something on its standard input, and a time it may take, after which it is killed.

use client::{Error, Result};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What a command did.
#[derive(Clone, Debug, Default)]
pub struct Ran {
    /// Its exit status; none when a signal (or the time limit) ended it.
    pub code: Option<i32>,
    /// What it printed.
    pub stdout: String,
    /// What it printed on its standard error.
    pub stderr: String,
}

impl Ran {
    /// Whether it exited 0.
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }

    /// Its exit, for a message: `exit 3`, or `a signal`.
    pub fn exit(&self) -> String {
        self.code
            .map_or_else(|| "a signal".to_string(), |c| format!("exit {c}"))
    }

    /// The last line it printed on its standard error, or on its output, for a message.
    pub fn last_line(&self) -> String {
        let pick = |t: &str| {
            t.lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.trim().chars().take(300).collect::<String>())
        };
        pick(&self.stderr)
            .or_else(|| pick(&self.stdout))
            .unwrap_or_default()
    }
}

/// Runs `argv` in `cwd` (the plugin's own when none) with `env` (the plugin's environment, which the
/// core gave it) and `extra` over it, writing `input` to its standard input. Fails when it can't be
/// started; a command that outlives `timeout` is killed and answers with no code.
pub fn run(
    argv: &[String],
    env: &BTreeMap<String, String>,
    extra: &BTreeMap<String, String>,
    cwd: Option<&Path>,
    input: Option<String>,
    timeout: Duration,
) -> Result<Ran> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Error::new("the command is empty"))?;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env_clear()
        .envs(env)
        .envs(extra)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd.filter(|d| !d.as_os_str().is_empty()) {
        cmd.current_dir(dir);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| Error::new(format!("couldn't start {program}: {e}")))?;
    let writer = child.stdin.take().map(|mut w| {
        let text = input.unwrap_or_default();
        std::thread::spawn(move || {
            let _ = w.write_all(text.as_bytes());
        })
    });
    let reader = |r: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut r) = r {
                let _ = r.read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        })
    };
    let out = reader(
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    );
    let err = reader(
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    );
    let started = Instant::now();
    let status = loop {
        match child.try_wait()? {
            Some(st) => break Some(st),
            None if started.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    if status.is_none() {
        // Something it started may still hold its output open: what it printed is left behind.
        return Ok(Ran {
            code: None,
            stdout: String::new(),
            stderr: format!(
                "{program} took longer than {} s and was stopped",
                timeout.as_secs()
            ),
        });
    }
    if let Some(w) = writer {
        let _ = w.join();
    }
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    Ok(Ran {
        code: status.and_then(|s| s.code()),
        stdout,
        stderr,
    })
}

/// Whether a program can be found: a path that is a file, or a name on `PATH`.
pub fn found(program: &str, env: &BTreeMap<String, String>) -> bool {
    if program.is_empty() {
        return false;
    }
    if program.contains(std::path::MAIN_SEPARATOR) || program.contains('/') {
        return Path::new(program).is_file();
    }
    let path = client::var_in(env, "PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| {
        let p = dir.join(program);
        p.is_file() || (cfg!(windows) && dir.join(format!("{program}.exe")).is_file())
    })
}

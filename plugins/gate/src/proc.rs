//! Processes: running a configured command with a deadline, saying it still runs while it does, and
//! telling whether a process that holds a slot is still the one that took it.
//!
//! No shell reads anything here: a command is its arguments. A program named by a relative path with a
//! separator, as `scripts/stack`, is found from the directory it runs in.

use client::{Error, Result};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Where a command's standard output goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// Nowhere.
    Null,
    /// To this process's standard error, as a plugin's standard output is the protocol's.
    Stderr,
    /// Kept, and given back.
    Capture,
}

/// A command to run.
#[derive(Clone, Debug)]
pub struct Run {
    /// Its arguments, the program first.
    pub argv: Vec<String>,
    /// The directory it runs in.
    pub cwd: PathBuf,
    /// Its whole environment.
    pub env: BTreeMap<String, String>,
    /// How long it may take; it is stopped after.
    pub timeout: Option<Duration>,
    /// Where its output goes. Its standard error is this process's.
    pub output: Output,
}

/// How a command ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ended {
    /// Its exit code, when it exited.
    pub code: Option<i32>,
    /// The signal that ended it, on Unix.
    pub signal: Option<i32>,
    /// Whether it was stopped for taking too long.
    pub timed_out: bool,
    /// Its output, when captured.
    pub stdout: String,
    /// How long it ran, in milliseconds.
    pub ms: u64,
}

impl Ended {
    /// Whether it exited 0.
    pub fn ok(&self) -> bool {
        self.code == Some(0) && !self.timed_out
    }

    /// The status a shell would report: its code, 128 and the signal's number, 124 for too long.
    pub fn status(&self) -> u8 {
        if self.timed_out {
            return 124;
        }
        match (self.code, self.signal) {
            (Some(c), _) => u8::try_from(c).unwrap_or(1),
            (None, Some(s)) => u8::try_from(s.saturating_add(128)).unwrap_or(255),
            _ => 1,
        }
    }

    /// In words: `exited 0`, `killed by signal 9`, `stopped after 30s`.
    pub fn text(&self) -> String {
        if self.timed_out {
            return format!("stopped after {}s", self.ms / 1000);
        }
        match (self.code, self.signal) {
            (Some(c), _) => format!("exited {c}"),
            (None, Some(s)) => format!("killed by signal {s}"),
            _ => "ended".into(),
        }
    }
}

/// The program as the command runs it: a relative path with a separator found from `cwd`.
pub fn program(argv0: &str, cwd: &Path) -> PathBuf {
    let p = Path::new(argv0);
    if p.is_relative() && (argv0.contains('/') || argv0.contains('\\')) {
        cwd.join(p)
    } else {
        p.to_path_buf()
    }
}

#[cfg(unix)]
fn signal_of(st: &std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    st.signal()
}

#[cfg(not(unix))]
fn signal_of(_: &std::process::ExitStatus) -> Option<i32> {
    None
}

/// Runs a command to its end, or its deadline, calling `still` every minute it runs. An error only when
/// it couldn't start.
pub fn run(r: &Run, still: &mut dyn FnMut(&str)) -> Result<Ended> {
    let (first, args) = r
        .argv
        .split_first()
        .ok_or_else(|| Error::new("an empty command"))?;
    let mut cmd = Command::new(program(first, &r.cwd));
    cmd.args(args)
        .current_dir(&r.cwd)
        .env_clear()
        .envs(&r.env)
        .stdin(Stdio::null());
    match r.output {
        Output::Null => {
            cmd.stdout(Stdio::null());
        }
        Output::Stderr => {
            cmd.stdout(Stdio::from(std::io::stderr()));
        }
        Output::Capture => {
            cmd.stdout(Stdio::piped());
        }
    }
    let started = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| Error::new(format!("couldn't start {first}: {e}")))?;
    let reader = child.stdout.take().map(|mut out| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = out.read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        })
    });
    let mut said = Instant::now();
    let mut ended = Ended::default();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                ended.code = st.code();
                ended.signal = signal_of(&st);
                break;
            }
            Ok(None) => {}
            Err(e) => return Err(Error::new(format!("waiting for {first}: {e}"))),
        }
        if r.timeout.is_some_and(|t| started.elapsed() >= t) {
            let _ = child.kill();
            let _ = child.wait();
            ended.timed_out = true;
            break;
        }
        if said.elapsed() >= Duration::from_secs(60) {
            said = Instant::now();
            still(&format!(
                "{} still runs, {}s in",
                first,
                started.elapsed().as_secs()
            ));
        }
        let wait = started
            .elapsed()
            .min(Duration::from_millis(100))
            .max(Duration::from_millis(5));
        std::thread::sleep(wait);
    }
    ended.ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    if let Some(h) = reader {
        ended.stdout = h.join().unwrap_or_default();
    }
    Ok(ended)
}

/// Runs a short command and says whether it exited 0 in time; its output is discarded.
pub fn succeeds(
    argv: &[String],
    cwd: &Path,
    env: &BTreeMap<String, String>,
    timeout: Duration,
) -> Result<Ended> {
    run(
        &Run {
            argv: argv.to_vec(),
            cwd: cwd.to_path_buf(),
            env: env.clone(),
            timeout: Some(timeout),
            output: Output::Null,
        },
        &mut |_| {},
    )
}

fn quiet(program: &str, args: &[&str]) -> Option<std::process::Output> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .output()
        .ok()
}

/// When a process started, as the OS says (`ps -o lstart=`), so a slot isn't held by another process
/// that was given the same id later. Empty where it can't be read.
pub fn started(pid: u32) -> String {
    if cfg!(windows) {
        return String::new();
    }
    quiet("ps", &["-o", "lstart=", "-p", &pid.to_string()])
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Whether a process is alive and, when `since` is known, still the one that started then.
pub fn alive(pid: u32, since: &str) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    let exists = if cfg!(windows) {
        quiet("tasklist", &["/FI", &format!("PID eq {pid}"), "/NH"]).is_some_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .any(|w| w == pid.to_string())
        })
    } else {
        match quiet("kill", &["-0", &pid.to_string()]) {
            Some(o) if o.status.success() => true,
            // Another user's process: it exists.
            Some(o) => String::from_utf8_lossy(&o.stderr).contains("not permitted"),
            None => true,
        }
    };
    if !exists {
        return false;
    }
    if since.is_empty() {
        return true;
    }
    let now = started(pid);
    now.is_empty() || now == since
}

/// The process a command run from a shell belongs to: the parent of the `ratchet` that started this
/// plugin, which is the shell or script. This process's own parent where that can't be read.
pub fn caller() -> u32 {
    #[cfg(unix)]
    {
        let parent = std::os::unix::process::parent_id();
        quiet("ps", &["-o", "ppid=", "-p", &parent.to_string()])
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
            .filter(|p: &u32| *p > 1)
            .unwrap_or(parent)
    }
    #[cfg(not(unix))]
    {
        std::process::id()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn a_dead_process_is_not_alive_and_this_one_is() {
        assert!(alive(std::process::id(), ""));
        assert!(!alive(0, ""));
        if cfg!(unix) {
            let mut c = Command::new("true").spawn().unwrap();
            let pid = c.id();
            c.wait().unwrap();
            assert!(!alive(pid, ""));
            let mut c = Command::new("sleep").arg("5").spawn().unwrap();
            let since = started(c.id());
            assert!(!since.is_empty());
            assert!(alive(c.id(), &since));
            assert!(!alive(c.id(), "a time it didn't start"), "a reused id");
            c.kill().unwrap();
            c.wait().unwrap();
            assert!(!alive(c.id(), &since));
        }
    }

    #[cfg(unix)]
    #[test]
    fn commands_end_and_time_out() {
        let env: BTreeMap<String, String> = std::env::vars().collect();
        let dir = std::env::temp_dir();
        let r = |argv: &[&str], timeout: u64| Run {
            argv: argv.iter().map(|s| s.to_string()).collect(),
            cwd: dir.clone(),
            env: env.clone(),
            timeout: Some(Duration::from_millis(timeout)),
            output: Output::Capture,
        };
        let e = run(&r(&["sh", "-c", "echo hi; exit 3"], 5000), &mut |_| {}).unwrap();
        assert_eq!((e.code, e.stdout.trim(), e.status()), (Some(3), "hi", 3));
        let e = run(&r(&["sleep", "5"], 200), &mut |_| {}).unwrap();
        assert!(e.timed_out && e.status() == 124, "{e:?}");
        assert!(run(&r(&["no-such-program-here"], 100), &mut |_| {}).is_err());
    }
}

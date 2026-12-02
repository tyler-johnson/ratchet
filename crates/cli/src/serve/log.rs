//! The daemon's log: every line it says also goes to `<git dir>/ratchet/serve/serve.log`, each with its
//! time, so a person (or `ratchet status --machine`) can read what it did after the terminal that ran it
//! is gone. When the file passes `[serve] log_max` bytes (1 MiB) it becomes `serve.log.1`, the one
//! before `serve.log.2`, and so on to `[serve] log_keep` (3); older ones go.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The log's file name in the daemon's directory.
pub(crate) const FILE: &str = "serve.log";

/// A file that rotates by size.
pub(crate) struct Rotating {
    path: PathBuf,
    max: u64,
    keep: usize,
    file: Option<File>,
    size: u64,
}

impl Rotating {
    pub(crate) fn open(path: PathBuf, max: u64, keep: usize) -> Rotating {
        let size = std::fs::metadata(&path).map_or(0, |m| m.len());
        Rotating {
            path,
            max: max.max(4096),
            keep: keep.max(1),
            file: None,
            size,
        }
    }

    fn rotated(&self, n: usize) -> PathBuf {
        let mut name = self.path.as_os_str().to_owned();
        name.push(format!(".{n}"));
        PathBuf::from(name)
    }

    fn rotate(&mut self) {
        self.file = None;
        let _ = std::fs::remove_file(self.rotated(self.keep));
        for n in (1..self.keep).rev() {
            let _ = std::fs::rename(self.rotated(n), self.rotated(n + 1));
        }
        let _ = std::fs::rename(&self.path, self.rotated(1));
        self.size = 0;
    }

    /// Writes one line, with its time; a log that can't be written is passed over, never the daemon.
    pub(crate) fn line(&mut self, text: &str) {
        let line = format!("{} {text}\n", stamp(now_ms()));
        if self.size > 0 && self.size + line.len() as u64 > self.max {
            self.rotate();
        }
        if self.file.is_none() {
            self.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
                .ok();
        }
        if let Some(f) = &mut self.file
            && f.write_all(line.as_bytes()).is_ok()
        {
            self.size += line.len() as u64;
        }
    }
}

/// What the daemon writes: to where it wrote before, and to the log, line by line.
pub(crate) struct Tee {
    out: Box<dyn Write>,
    log: Rotating,
    partial: Vec<u8>,
}

impl Tee {
    pub(crate) fn new(out: Box<dyn Write>, log: Rotating) -> Tee {
        Tee {
            out,
            log,
            partial: Vec::new(),
        }
    }
}

impl Write for Tee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.out.write_all(buf)?;
        self.partial.extend_from_slice(buf);
        while let Some(at) = self.partial.iter().position(|b| *b == b'\n') {
            let rest = self.partial.split_off(at + 1);
            let line = std::mem::replace(&mut self.partial, rest);
            let text = String::from_utf8_lossy(&line);
            self.log.line(text.trim_end_matches('\n'));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}

/// The last `n` lines of the log, the rotated file's too when the current one holds fewer.
pub(crate) fn tail(dir: &Path, n: usize) -> Vec<String> {
    let read = |p: &Path| -> Vec<String> {
        File::open(p)
            .map(|f| {
                BufReader::new(f)
                    .lines()
                    .map_while(std::result::Result::ok)
                    .collect()
            })
            .unwrap_or_default()
    };
    let path = dir.join(FILE);
    let mut lines = read(&path);
    if lines.len() < n {
        let mut older = read(&dir.join(format!("{FILE}.1")));
        older.append(&mut lines);
        lines = older;
    }
    let skip = lines.len().saturating_sub(n);
    lines.into_iter().skip(skip).collect()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// `2026-12-01T09:30:05Z`, in UTC.
pub(crate) fn stamp(ms: u64) -> String {
    let secs = i64::try_from(ms / 1000).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn lines_are_stamped_kept_and_rotated() {
        assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(stamp(1_772_000_000_000), "2026-02-25T06:13:20Z");
        let dir = tempfile::tempdir().unwrap();
        let log = Rotating::open(dir.path().join(FILE), 4096, 2);
        let mut tee = Tee::new(Box::new(std::io::sink()), log);
        for n in 0..200 {
            writeln!(tee, "line {n} {}", "x".repeat(40)).unwrap();
        }
        write!(tee, "half").unwrap();
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&format!("{FILE}.1")), "{names:?}");
        assert!(names.contains(&format!("{FILE}.2")), "{names:?}");
        assert!(!names.contains(&format!("{FILE}.3")), "{names:?}");
        let last = tail(dir.path(), 3);
        assert_eq!(last.len(), 3);
        assert!(last[2].contains(" line 199 "), "{last:?}");
        assert!(
            !last.iter().any(|l| l.contains("half")),
            "a partial line waits for its end"
        );
        for f in [FILE, &format!("{FILE}.1")] {
            let size = std::fs::metadata(dir.path().join(f)).unwrap().len();
            assert!(size <= 4096, "{f} is {size} bytes");
        }
    }
}

//! The only place in the worktree manager that runs git (C-38, C-40).
//!
//! Git runs through [`std::process::Command`] with an absolute path and an
//! argument array, never through a shell. Every call:
//!
//! - runs in the repository root (`current_dir`);
//! - gets `-c core.longpaths=true` (C-37) and `-c core.fsmonitor=false`
//!   (trust model) before the subcommand;
//! - has the git variables that could redirect it to another repository or
//!   inject config removed from its environment, and `GIT_TERMINAL_PROMPT=0`;
//! - is killed when it runs longer than its timeout.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::WorktreeError;

/// Oldest git that has everything the manager needs, such as
/// `git worktree list --porcelain -z`.
pub(crate) const MIN_GIT: (u32, u32) = (2, 36);

/// Largest `stderr` kept in [`WorktreeError::Git`], in bytes.
pub(crate) const MAX_STDERR: usize = 4096;

/// Variables removed from every git child's environment, on top of every
/// `GIT_CONFIG_KEY_*` and `GIT_CONFIG_VALUE_*`. The first eight are the ones
/// spec 004 lists; the rest also point git at another repository's data.
const CLEARED_VARS: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_COMMON_DIR",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
];

/// Prefixes of indexed config variables, also removed.
const CLEARED_PREFIXES: &[&str] = &["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"];

/// What a finished git call produced.
#[derive(Debug)]
pub(crate) struct Output {
    pub(crate) code: Option<i32>,
    pub(crate) success: bool,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

impl Output {
    /// The typed error for a call that failed.
    pub(crate) fn into_error(self) -> WorktreeError {
        WorktreeError::Git {
            code: self.code,
            stderr: truncate_stderr(&self.stderr),
        }
    }
}

/// Runs git for one repository.
#[derive(Debug, Clone)]
pub(crate) struct Git {
    exe: PathBuf,
    cwd: PathBuf,
    timeout: Duration,
}

impl Git {
    pub(crate) fn new(exe: PathBuf, cwd: PathBuf, timeout: Duration) -> Self {
        Self { exe, cwd, timeout }
    }

    pub(crate) fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    /// Builds the command: absolute git, fixed `-c` options, clean environment.
    fn command<I, S>(&self, args: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut cmd = Command::new(&self.exe);
        // C-37: long paths on Windows. Git ignores `core.longpaths` on other
        // systems, so passing it on every OS is harmless and keeps one layout.
        cmd.args(["-c", "core.longpaths=true", "-c", "core.fsmonitor=false"]);
        cmd.args(args);
        cmd.current_dir(&self.cwd);
        for var in CLEARED_VARS {
            cmd.env_remove(var);
        }
        for (key, _) in std::env::vars_os() {
            if let Some(key) = key.to_str() {
                if CLEARED_PREFIXES.iter().any(|p| key.starts_with(p)) {
                    cmd.env_remove(key);
                }
            }
        }
        cmd.env("GIT_TERMINAL_PROMPT", "0");
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    /// Runs git and returns its output, whatever its exit code.
    pub(crate) fn run_raw<I, S>(&self, args: I) -> Result<Output, WorktreeError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let start = Instant::now();
        let deadline = start + self.timeout;
        let mut child = self.command(args).spawn().map_err(WorktreeError::Io)?;
        let stdout = spawn_reader(child.stdout.take());
        let stderr = spawn_reader(child.stderr.take());
        let status = wait_with_deadline(&mut child, deadline)?;
        // The pipes close when git exits, unless a hook left a grandchild
        // holding them, so the readers get a bounded grace period.
        let grace = deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_secs(2));
        let stdout = collect(stdout, grace)?;
        let stderr = collect(stderr, grace)?;
        Ok(Output {
            code: status.code(),
            success: status.success(),
            stdout,
            stderr,
        })
    }

    /// Runs git and returns its stdout, or [`WorktreeError::Git`] when it fails.
    pub(crate) fn run<I, S>(&self, args: I) -> Result<Vec<u8>, WorktreeError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let out = self.run_raw(args)?;
        if out.success {
            Ok(out.stdout)
        } else {
            Err(out.into_error())
        }
    }

    /// Checks that git is at least [`MIN_GIT`].
    pub(crate) fn check_version(&self) -> Result<(), WorktreeError> {
        let out = self.run(["version"])?;
        let text = String::from_utf8_lossy(&out).trim().to_owned();
        match parse_version(&text) {
            Some(v) if v >= MIN_GIT => Ok(()),
            _ => Err(WorktreeError::GitTooOld { found: text }),
        }
    }
}

/// Finds git as an absolute path, looking only at absolute `PATH` entries.
pub(crate) fn find_git() -> Result<PathBuf, WorktreeError> {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let path = std::env::var_os("PATH").ok_or(WorktreeError::GitNotFound)?;
    std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .ok_or(WorktreeError::GitNotFound)
}

/// Reads `major.minor` from `git version 2.51.0.windows.2`.
pub(crate) fn parse_version(text: &str) -> Option<(u32, u32)> {
    let rest = text.strip_prefix("git version ")?;
    let mut parts = rest.split(|c: char| !c.is_ascii_digit());
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// Cuts `stderr` to [`MAX_STDERR`] bytes, on a character boundary.
pub(crate) fn truncate_stderr(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let text = text.trim_end();
    if text.len() <= MAX_STDERR {
        return text.to_owned();
    }
    let mut end = MAX_STDERR;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

type Reader = Option<mpsc::Receiver<std::io::Result<Vec<u8>>>>;

fn spawn_reader<R: Read + Send + 'static>(pipe: Option<R>) -> Reader {
    let mut pipe = pipe?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let res = pipe.read_to_end(&mut buf).map(|_| buf);
        let _ = tx.send(res);
    });
    Some(rx)
}

fn collect(reader: Reader, grace: Duration) -> Result<Vec<u8>, WorktreeError> {
    match reader {
        None => Ok(Vec::new()),
        Some(rx) => match rx.recv_timeout(grace) {
            Ok(res) => res.map_err(WorktreeError::Io),
            Err(_) => Err(WorktreeError::Timeout),
        },
    }
}

fn wait_with_deadline(
    child: &mut Child,
    deadline: Instant,
) -> Result<std::process::ExitStatus, WorktreeError> {
    let mut poll = Duration::from_millis(1);
    loop {
        if let Some(status) = child.try_wait().map_err(WorktreeError::Io)? {
            return Ok(status);
        }
        let now = Instant::now();
        if now >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(WorktreeError::Timeout);
        }
        thread::sleep(poll.min(deadline - now));
        poll = (poll * 2).min(Duration::from_millis(20));
    }
}

/// `true` when the path's text starts with `-`, so git could read it as an
/// option.
pub(crate) fn starts_with_dash(path: &Path) -> bool {
    path.as_os_str().to_string_lossy().starts_with('-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_git_versions() {
        assert_eq!(parse_version("git version 2.51.0.windows.2"), Some((2, 51)));
        assert_eq!(parse_version("git version 2.36.0"), Some((2, 36)));
        assert_eq!(parse_version("git version 2.9"), Some((2, 9)));
        assert_eq!(parse_version("nonsense"), None);
        assert!(parse_version("git version 2.35.1").unwrap() < MIN_GIT);
    }

    #[test]
    fn stderr_is_cut_to_4_kib() {
        let long = "é".repeat(5000);
        let cut = truncate_stderr(long.as_bytes());
        assert!(cut.len() <= MAX_STDERR);
        assert!(cut.chars().all(|c| c == 'é'));
    }
}

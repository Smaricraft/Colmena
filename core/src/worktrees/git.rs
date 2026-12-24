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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use super::WorktreeError;

/// Oldest git that has everything the manager needs, such as
/// `git worktree list --porcelain -z`.
pub(crate) const MIN_GIT: (u32, u32) = (2, 36);

/// Largest `stderr` kept in [`WorktreeError::Git`], in bytes.
pub(crate) const MAX_STDERR: usize = 4096;

/// Largest stdout git may print before the call fails, in bytes (8 MiB).
pub(crate) const MAX_STDOUT_BYTES: usize = 8 * 1024 * 1024;

/// Largest stderr git may print before the call fails, in bytes (64 KiB).
/// The error still keeps at most [`MAX_STDERR`] of it.
pub(crate) const MAX_STDERR_BYTES: usize = 64 * 1024;

/// Variables removed from every git child's environment, on top of every
/// `GIT_CONFIG_KEY_*` and `GIT_CONFIG_VALUE_*`. The first eight are the ones
/// spec 004 lists; the rest also point git at another repository's data, or
/// at other programs to run (`GIT_EXEC_PATH`).
/// Names are matched case-insensitively, as Windows environment names are.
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
    "GIT_EXEC_PATH",
];

/// Prefixes of indexed config variables, also removed.
const CLEARED_PREFIXES: &[&str] = &["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"];

/// `true` when an environment variable must not reach git. The comparison
/// ignores case, because Windows environment names are case-insensitive.
pub(crate) fn is_cleared_var(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    CLEARED_VARS.contains(&upper.as_str()) || CLEARED_PREFIXES.iter().any(|p| upper.starts_with(p))
}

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
    max_stdout: usize,
    max_stderr: usize,
}

impl Git {
    pub(crate) fn new(exe: PathBuf, cwd: PathBuf, timeout: Duration) -> Self {
        Self {
            exe,
            cwd,
            timeout,
            max_stdout: MAX_STDOUT_BYTES,
            max_stderr: MAX_STDERR_BYTES,
        }
    }

    /// Overrides the output caps. Used by tests to hit them cheaply.
    #[cfg(test)]
    pub(crate) fn set_output_limits(&mut self, max_stdout: usize, max_stderr: usize) {
        self.max_stdout = max_stdout;
        self.max_stderr = max_stderr;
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
            if key.to_str().is_some_and(is_cleared_var) {
                cmd.env_remove(&key);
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
        let over = Arc::new(AtomicBool::new(false));
        let stdout = spawn_reader(child.stdout.take(), self.max_stdout, &over);
        let stderr = spawn_reader(child.stderr.take(), self.max_stderr, &over);
        let status = wait_with_deadline(&mut child, deadline, &over)?;
        // The pipes close when git exits, unless a hook left a grandchild
        // holding them, so the readers get a bounded grace period.
        let grace = deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_secs(2));
        let stdout = collect(stdout, grace, "stdout", self.max_stdout)?;
        let stderr = collect(stderr, grace, "stderr", self.max_stderr)?;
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

/// What a reader thread found.
enum ReadError {
    Io(std::io::Error),
    /// The stream went past its cap.
    TooLarge,
}

type Reader = Option<mpsc::Receiver<Result<Vec<u8>, ReadError>>>;

/// Reads a pipe on its own thread, keeping at most `limit` bytes. Past the
/// cap it sets `over` (so the caller kills git), drops the pipe and reports
/// [`ReadError::TooLarge`], so memory never grows beyond `limit` plus one chunk.
fn spawn_reader<R: Read + Send + 'static>(
    pipe: Option<R>,
    limit: usize,
    over: &Arc<AtomicBool>,
) -> Reader {
    let mut pipe = pipe?;
    let over = Arc::clone(over);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        let res = loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break Ok(buf),
                Ok(n) => {
                    if buf.len() + n > limit {
                        over.store(true, Ordering::SeqCst);
                        break Err(ReadError::TooLarge);
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => break Err(ReadError::Io(e)),
            }
        };
        let _ = tx.send(res);
    });
    Some(rx)
}

fn collect(
    reader: Reader,
    grace: Duration,
    name: &str,
    limit: usize,
) -> Result<Vec<u8>, WorktreeError> {
    match reader {
        None => Ok(Vec::new()),
        Some(rx) => match rx.recv_timeout(grace) {
            Ok(Ok(bytes)) => Ok(bytes),
            Ok(Err(ReadError::Io(e))) => Err(WorktreeError::Io(e)),
            Ok(Err(ReadError::TooLarge)) => Err(WorktreeError::Git {
                code: None,
                stderr: format!("git {name} was larger than {limit} bytes; the call was stopped"),
            }),
            Err(_) => Err(WorktreeError::Timeout),
        },
    }
}

fn wait_with_deadline(
    child: &mut Child,
    deadline: Instant,
    over: &AtomicBool,
) -> Result<std::process::ExitStatus, WorktreeError> {
    let mut poll = Duration::from_millis(1);
    loop {
        if let Some(status) = child.try_wait().map_err(WorktreeError::Io)? {
            return Ok(status);
        }
        if over.load(Ordering::SeqCst) {
            // A reader hit its cap: stop git instead of letting it block on a
            // full pipe. `collect` then reports which stream was too large.
            let _ = child.kill();
            return child.wait().map_err(WorktreeError::Io);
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

    /// C-38: environment names are matched case-insensitively, and
    /// `GIT_EXEC_PATH` is cleared too.
    #[test]
    fn c38_cleared_vars_ignore_case() {
        for key in [
            "GIT_CONFIG_KEY_0",
            "git_config_key_0",
            "Git_Config_Value_12",
            "git_config_count",
            "Git_Dir",
            "git_exec_path",
            "GIT_EXEC_PATH",
        ] {
            assert!(is_cleared_var(key), "{key} should be cleared");
        }
        for key in ["PATH", "GIT_TERMINAL_PROMPT", "GIT_CONFIGURATION", "HOME"] {
            assert!(!is_cleared_var(key), "{key} should be kept");
        }
    }

    /// C-40: a reader stops at its cap with `TooLarge` and sets the flag.
    #[test]
    fn c40_reader_stops_at_cap() {
        let over = Arc::new(AtomicBool::new(false));
        let data = std::io::Cursor::new(vec![b'x'; 100_000]);
        let rx = spawn_reader(Some(data), 1000, &over).unwrap();
        let res = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(res, Err(ReadError::TooLarge)));
        assert!(over.load(Ordering::SeqCst));

        let over = Arc::new(AtomicBool::new(false));
        let data = std::io::Cursor::new(vec![b'x'; 1000]);
        let rx = spawn_reader(Some(data), 1000, &over).unwrap();
        let res = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(res, Ok(v) if v.len() == 1000));
        assert!(!over.load(Ordering::SeqCst));
    }

    #[test]
    fn stderr_is_cut_to_4_kib() {
        let long = "é".repeat(5000);
        let cut = truncate_stderr(long.as_bytes());
        assert!(cut.len() <= MAX_STDERR);
        assert!(cut.chars().all(|c| c == 'é'));
    }
}

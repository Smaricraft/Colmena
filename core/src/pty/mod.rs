//! Terminal sessions over a pseudoconsole (feature 014, T1).
//!
//! A [`PtyManager`] starts programs on a ConPTY (a Unix PTY elsewhere, for
//! tests only), keeps the last 1 MiB of each session's output, and streams it
//! to any number of subscribers. It moves bytes and never parses them: the
//! terminal emulation lives in the webview.
//!
//! Privacy (C-139): terminal bytes are never written to the event bus, event
//! storage, or any log or trace. This module publishes no events; callers do.

mod backend;
mod session;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod win;

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use backend::{NativeBackend, PtyBackend};
use session::{lock, Session, Status};
pub use session::{PtyEvent, Subscription};

#[cfg(windows)]
pub(crate) type JobHandle = win::Job;
#[cfg(not(windows))]
pub(crate) type JobHandle = ();

const MAX_SESSIONS: usize = 16;
const MAX_ENDED: usize = 16;
const MAX_WRITE: usize = 64 * 1024;

/// An opaque, random session id (128 bits, shown as 32 hex digits).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PtyId(u128);

impl fmt::Display for PtyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

impl fmt::Debug for PtyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PtyId({self})")
    }
}

impl FromStr for PtyId {
    type Err = PtyError;

    fn from_str(s: &str) -> Result<Self, PtyError> {
        if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(PtyError::UnknownSession);
        }
        u128::from_str_radix(s, 16)
            .map(PtyId)
            .map_err(|_| PtyError::UnknownSession)
    }
}

/// What to run (C-135).
#[derive(Debug, Clone)]
pub struct PtySpec {
    /// Absolute path to an existing file. Never looked up in `PATH`.
    pub program: PathBuf,
    /// Quoted by the manager with the standard Windows (MSVC) rules.
    pub args: Vec<OsString>,
    /// Windows only: appended to the quoted program path as is, with one
    /// space, for `cmd.exe /d /s /c "..."`. `args` must then be empty.
    pub raw_args: Option<OsString>,
    /// Absolute path to an existing folder.
    pub cwd: PathBuf,
    /// Added to the inherited environment.
    pub env: Vec<(OsString, OsString)>,
    /// 20 to 500.
    pub cols: u16,
    /// 5 to 200.
    pub rows: u16,
}

/// Why a call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyError {
    /// The program is not an absolute path to an existing file.
    BadProgram,
    /// `raw_args` where it is not allowed, or together with `args`, or an
    /// argument that contains NUL.
    BadArgs,
    /// The working directory is not an absolute path to an existing folder.
    BadCwd,
    /// Columns or rows out of range.
    BadSize,
    /// An empty key, a key with `=` or NUL, or a value with NUL.
    BadEnv,
    /// 16 sessions already run.
    TooManySessions,
    /// The operating system could not start the session. The text may contain
    /// the command line and the working directory, so show it to the user
    /// with care.
    Spawn(String),
    /// More than 64 KiB in one write.
    WriteTooLarge,
    /// The session has ended.
    Ended,
    /// No such session (never known, or removed).
    UnknownSession,
}

impl fmt::Display for PtyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PtyError::BadProgram => f.write_str("the program must be an absolute path to a file"),
            PtyError::BadArgs => f.write_str("the arguments are not valid"),
            PtyError::BadCwd => f.write_str("the working directory must be an absolute folder"),
            PtyError::BadSize => f.write_str("the terminal size is out of range"),
            PtyError::BadEnv => f.write_str("an environment entry is not valid"),
            PtyError::TooManySessions => f.write_str("too many terminal sessions are running"),
            PtyError::Spawn(m) => write!(f, "could not start the terminal: {m}"),
            PtyError::WriteTooLarge => f.write_str("more than 64 KiB in one write"),
            PtyError::Ended => f.write_str("the session has ended"),
            PtyError::UnknownSession => f.write_str("unknown terminal session"),
        }
    }
}

impl std::error::Error for PtyError {}

#[derive(Default)]
struct Registry {
    map: HashMap<PtyId, Arc<Session>>,
    /// Places taken by sessions that are still starting.
    reserved: usize,
    /// Ended sessions, oldest first (C-138).
    ended: VecDeque<PtyId>,
}

pub(crate) struct Shared {
    registry: Mutex<Registry>,
}

impl Shared {
    /// A session just ended: keep it, but only the 16 most recent ended ones.
    pub(crate) fn session_ended(&self, id: PtyId) {
        let evicted = {
            let mut reg = lock(&self.registry);
            if !reg.map.contains_key(&id) {
                return;
            }
            reg.ended.push_back(id);
            let mut out = Vec::new();
            while reg.ended.len() > MAX_ENDED {
                if let Some(old) = reg.ended.pop_front() {
                    if let Some(s) = reg.map.remove(&old) {
                        out.push(s);
                    }
                }
            }
            out
        };
        for s in evicted {
            s.mark_removed();
        }
    }
}

/// Starts and owns terminal sessions.
pub struct PtyManager {
    shared: Arc<Shared>,
    backend: Arc<dyn PtyBackend>,
}

impl Default for PtyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PtyManager {
    pub fn new() -> PtyManager {
        Self::with_backend(Arc::new(NativeBackend))
    }

    pub(crate) fn with_backend(backend: Arc<dyn PtyBackend>) -> PtyManager {
        PtyManager {
            shared: Arc::new(Shared {
                registry: Mutex::new(Registry::default()),
            }),
            backend,
        }
    }

    /// Starts a session (C-135).
    pub fn spawn(&self, spec: PtySpec) -> Result<PtyId, PtyError> {
        validate(&spec)?;
        let mut raw = [0u8; 16];
        getrandom::fill(&mut raw).map_err(|_| PtyError::Spawn("no source of randomness".into()))?;
        let id = PtyId(u128::from_be_bytes(raw));
        // Take a place, then start without holding the registry lock: starting
        // a process is slow and must not stall the other sessions.
        {
            let mut reg = lock(&self.shared.registry);
            let running = reg.map.values().filter(|s| s.is_running()).count();
            if running + reg.reserved >= MAX_SESSIONS {
                return Err(PtyError::TooManySessions);
            }
            reg.reserved += 1;
        }
        let mut slot = Slot {
            shared: &self.shared,
            held: true,
        };
        let started = self.start(&spec);
        let mut reg = lock(&self.shared.registry);
        reg.reserved -= 1;
        slot.held = false;
        let (spawned, job) = started?;
        let backend::Spawned {
            reader,
            writer,
            control,
            child,
            killer,
            ..
        } = spawned;

        if reg.map.contains_key(&id) {
            // 2^-128: never in practice, but an id is never reused.
            killer.kill();
            return Err(PtyError::Spawn("session id collision".into()));
        }
        let session = Session::new(id, writer, control, killer, job);
        // In the registry before the threads run, so a session that ends at
        // once is still found when it is counted as ended.
        reg.map.insert(id, session.clone());
        drop(reg);
        if let Err(e) = session::start_threads(&session, &self.shared, reader, child) {
            lock(&self.shared.registry).map.remove(&id);
            session.kill();
            return Err(PtyError::Spawn(format!("threads: {e}")));
        }
        log::debug!("pty session {id} started");
        Ok(id)
    }

    /// Starts the process and puts it in its job. Takes no lock.
    fn start(&self, spec: &PtySpec) -> Result<(backend::Spawned, Option<JobHandle>), PtyError> {
        let mut spawned = self.backend.spawn(spec)?;
        #[cfg(windows)]
        let job = match spawned.process_handle.map(win::Job::attach).transpose() {
            Ok(job) => job,
            Err(e) => {
                spawned.killer.kill();
                // Drop our ends of the pipes before the pseudoconsole:
                // closing one nobody reads can hang (C-138).
                let backend::Spawned {
                    reader,
                    writer,
                    control,
                    ..
                } = spawned;
                drop(reader);
                drop(writer);
                drop(control);
                return Err(e);
            }
        };
        #[cfg(not(windows))]
        let job: Option<JobHandle> = None;
        if let Some(resume) = spawned.resume.take() {
            resume();
        }
        Ok((spawned, job))
    }

    fn get(&self, id: PtyId) -> Result<Arc<Session>, PtyError> {
        lock(&self.shared.registry)
            .map
            .get(&id)
            .cloned()
            .ok_or(PtyError::UnknownSession)
    }

    /// Writes up to 64 KiB to the session's input (C-136).
    pub fn write(&self, id: PtyId, bytes: &[u8]) -> Result<(), PtyError> {
        let session = self.get(id)?;
        if bytes.len() > MAX_WRITE {
            return Err(PtyError::WriteTooLarge);
        }
        if !session.is_running() {
            return Err(PtyError::Ended);
        }
        session.write(bytes)
    }

    /// Resizes the terminal. Ignored for an ended session (C-136).
    pub fn resize(&self, id: PtyId, cols: u16, rows: u16) -> Result<(), PtyError> {
        let session = self.get(id)?;
        check_size(cols, rows)?;
        if session.is_running() {
            session.resize(cols, rows);
        }
        Ok(())
    }

    /// Replay of the buffer, then live output (C-137).
    pub fn subscribe(&self, id: PtyId) -> Result<Subscription, PtyError> {
        Ok(self.get(id)?.subscribe())
    }

    /// The exit code of an ended session. `None` while it runs, or when the
    /// code is unknown (C-138).
    pub fn exit_status(&self, id: PtyId) -> Result<Option<i32>, PtyError> {
        match self.get(id)?.status() {
            Status::Ended(code) => Ok(code),
            Status::Running => Ok(None),
        }
    }

    /// Blocks until the session ends and gives its exit code (C-138).
    pub fn wait_exit(&self, id: PtyId) -> Result<Option<i32>, PtyError> {
        Ok(self.get(id)?.wait_exit())
    }

    /// Ends the whole process tree. Does nothing for an ended session.
    pub fn kill(&self, id: PtyId) -> Result<(), PtyError> {
        let session = self.get(id)?;
        if session.is_running() {
            session.kill();
        }
        Ok(())
    }

    /// Kills the session if it runs, frees its buffer and forgets the id.
    pub fn remove(&self, id: PtyId) -> Result<(), PtyError> {
        let session = {
            let mut reg = lock(&self.shared.registry);
            let session = reg.map.remove(&id).ok_or(PtyError::UnknownSession)?;
            reg.ended.retain(|e| *e != id);
            session
        };
        session.kill();
        session.mark_removed();
        Ok(())
    }

    /// Kills and removes every session. Dropping the manager does the same.
    pub fn shutdown(&self) {
        let sessions: Vec<Arc<Session>> = {
            let mut reg = lock(&self.shared.registry);
            reg.ended.clear();
            reg.map.drain().map(|(_, s)| s).collect()
        };
        for s in sessions {
            s.kill();
            s.mark_removed();
        }
    }
}

impl Drop for PtyManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn check_size(cols: u16, rows: u16) -> Result<(), PtyError> {
    if (20..=500).contains(&cols) && (5..=200).contains(&rows) {
        Ok(())
    } else {
        Err(PtyError::BadSize)
    }
}

fn has_nul(s: &std::ffi::OsStr) -> bool {
    s.to_string_lossy().contains('\0')
}

fn validate(spec: &PtySpec) -> Result<(), PtyError> {
    if !spec.program.is_absolute() || !spec.program.is_file() {
        return Err(PtyError::BadProgram);
    }
    // A batch file cannot be started directly with safe quoting: callers go
    // through `cmd.exe /d /s /c` with `raw_args` (C-142). Windows drops
    // trailing dots and spaces from a name (`x.cmd.` is `x.cmd`), and a `:`
    // in the file name names an alternate data stream, so both are handled.
    if cfg!(windows) {
        let name = spec
            .program
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.contains(':') {
            return Err(PtyError::BadProgram);
        }
        let ext = Path::new(name.trim_end_matches(['.', ' ']))
            .extension()
            .map(|e| e.to_ascii_lowercase());
        if ext.is_some_and(|e| e == "bat" || e == "cmd") {
            return Err(PtyError::BadProgram);
        }
    }
    if spec.args.iter().any(|a| has_nul(a)) {
        return Err(PtyError::BadArgs);
    }
    if let Some(raw) = &spec.raw_args {
        if !cfg!(windows) || !spec.args.is_empty() || has_nul(raw) {
            return Err(PtyError::BadArgs);
        }
    }
    if !spec.cwd.is_absolute() || !spec.cwd.is_dir() {
        return Err(PtyError::BadCwd);
    }
    check_size(spec.cols, spec.rows)?;
    for (key, value) in &spec.env {
        let k = key.to_string_lossy();
        if k.is_empty() || k.contains('=') || k.contains('\0') || has_nul(value) {
            return Err(PtyError::BadEnv);
        }
    }
    Ok(())
}

/// A reserved place. If starting panics, the place is given back.
struct Slot<'a> {
    shared: &'a Shared,
    held: bool,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        if self.held {
            lock(&self.shared.registry).reserved -= 1;
        }
    }
}

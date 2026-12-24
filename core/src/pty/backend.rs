//! The seam between the session logic and the operating system.
//!
//! [`PtyBackend`] is the small internal trait of decision 0005. The native
//! implementation uses `portable-pty` (ConPTY on Windows, a Unix PTY elsewhere,
//! for tests only). On Windows, a spec with `raw_args` is started by our own
//! ConPTY code in `win.rs`, because `portable-pty` always re-quotes arguments.

use std::io::{Read, Write};

use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};

use super::{PtyError, PtySpec};

/// Waits for the child process. Moved into the waiter thread.
pub(crate) trait ChildWait: Send {
    /// Blocks until the child exits. `None` when the code is unknown.
    fn wait(&mut self) -> Option<i32>;
}

/// Ends the child process. Shared with whoever calls `kill`.
pub(crate) trait ChildKill: Send + Sync {
    fn kill(&self);
}

/// The pseudoconsole itself. Dropping it closes the pseudoconsole.
pub(crate) trait Control: Send {
    fn resize(&mut self, cols: u16, rows: u16);
}

/// Everything a started session needs.
pub(crate) struct Spawned {
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    pub control: Box<dyn Control>,
    pub child: Box<dyn ChildWait>,
    pub killer: Box<dyn ChildKill>,
    /// The Windows process handle (as an integer), used to assign the child to
    /// its Job Object. `None` for backends that have no real process.
    pub process_handle: Option<usize>,
    /// Starts a child that was created suspended. Called once it is in its job.
    pub resume: Option<Box<dyn FnOnce() + Send>>,
}

pub(crate) trait PtyBackend: Send + Sync {
    fn spawn(&self, spec: &PtySpec) -> Result<Spawned, PtyError>;
}

/// The real backend.
pub(crate) struct NativeBackend;

impl PtyBackend for NativeBackend {
    fn spawn(&self, spec: &PtySpec) -> Result<Spawned, PtyError> {
        #[cfg(windows)]
        if spec.raw_args.is_some() {
            return super::win::spawn_raw(spec);
        }
        spawn_portable(spec)
    }
}

/// The environment of a session: ours (the app's) plus `spec.env`, which wins.
/// On Windows keys compare without case, and the result is sorted as
/// `CreateProcess` wants it. Shared by both spawn paths.
pub(crate) fn merged_env(spec: &PtySpec) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let all = std::env::vars_os().chain(spec.env.iter().cloned());
    let fold = |key: &std::ffi::OsStr| {
        let key = key.to_string_lossy().into_owned();
        if cfg!(windows) {
            key.to_uppercase()
        } else {
            key
        }
    };
    let mut vars: Vec<(String, std::ffi::OsString, std::ffi::OsString)> = Vec::new();
    for (key, value) in all {
        let folded = fold(&key);
        match vars.iter_mut().find(|(f, _, _)| *f == folded) {
            Some(slot) => *slot = (folded, key, value),
            None => vars.push((folded, key, value)),
        }
    }
    if cfg!(windows) {
        vars.sort_by(|a, b| a.0.cmp(&b.0));
    }
    vars.into_iter().map(|(_, k, v)| (k, v)).collect()
}

fn spawn_err(context: &str, err: impl std::fmt::Display) -> PtyError {
    PtyError::Spawn(format!("{context}: {err}"))
}

struct PortableControl(Box<dyn MasterPty + Send>);

impl Control for PortableControl {
    fn resize(&mut self, cols: u16, rows: u16) {
        let _ = self.0.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        });
    }
}

struct PortableWait(Box<dyn portable_pty::Child + Send + Sync>);

impl ChildWait for PortableWait {
    fn wait(&mut self) -> Option<i32> {
        // The exit code is a `u32`; on Windows an NTSTATUS such as 0xC000013A
        // becomes a negative `i32`, which is the usual way to show it.
        self.0.wait().ok().map(|s| s.exit_code() as i32)
    }
}

struct PortableKill(Box<dyn portable_pty::ChildKiller + Send + Sync>);

impl ChildKill for PortableKill {
    fn kill(&self) {
        // `clone_killer` gives a handle we can use from any thread.
        let mut killer = self.0.clone_killer();
        let _ = killer.kill();
    }
}

fn spawn_portable(spec: &PtySpec) -> Result<Spawned, PtyError> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: spec.rows,
            cols: spec.cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| spawn_err("open pty", e))?;

    let mut cmd = CommandBuilder::new(&spec.program);
    cmd.args(&spec.args);
    cmd.cwd(&spec.cwd);
    // `CommandBuilder` would add the registry environment on top of ours, so
    // both spawn paths use the one environment from `merged_env` instead.
    cmd.env_clear();
    for (key, value) in merged_env(spec) {
        cmd.env(key, value);
    }
    let child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| spawn_err("spawn", e))?;
    // The slave side must go away now, or the output pipe never reaches its
    // end when the child exits.
    drop(pair.slave);

    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| spawn_err("reader", e))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| spawn_err("writer", e))?;
    let killer = child.clone_killer();
    #[cfg(windows)]
    let process_handle = child.as_raw_handle().map(|h| h as usize);
    #[cfg(not(windows))]
    let process_handle = None;

    Ok(Spawned {
        reader,
        writer,
        control: Box::new(PortableControl(pair.master)),
        child: Box::new(PortableWait(child)),
        killer: Box::new(PortableKill(killer)),
        process_handle,
        resume: None,
    })
}

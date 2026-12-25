//! MVP workspace (spec 016): project folder check, program lookup, session
//! registry, frame encoding and the Tauri commands that drive the core
//! `PtyManager`. Temporary: spec 014 T5a replaces this module.
//!
//! Terminal bytes are never logged or stored here (C-139).

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde::Serialize;

pub const COLS: u16 = 120;
pub const ROWS: u16 = 30;

// ---------------------------------------------------------------- folders

/// Trims whitespace and one pair of surrounding double quotes.
pub fn clean_folder_input(raw: &str) -> &str {
    let t = raw.trim();
    t.strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(t)
        .trim()
}

/// Removes the Windows verbatim prefix: `\\?\C:\x` -> `C:\x`,
/// `\\?\UNC\server\share` -> `\\server\share`.
pub fn strip_verbatim(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        path.to_string()
    }
}

/// C-174: the path must be absolute, exist and be a directory. Returns the
/// canonical path without the verbatim prefix.
pub fn open_folder(raw: &str) -> Result<PathBuf, String> {
    let cleaned = clean_folder_input(raw);
    let p = Path::new(cleaned);
    if cleaned.is_empty() || !p.is_absolute() {
        return Err("Folder not found".into());
    }
    let meta = std::fs::metadata(p).map_err(|_| "Folder not found".to_string())?;
    if !meta.is_dir() {
        return Err("Not a folder".into());
    }
    let canon = std::fs::canonicalize(p).map_err(|_| "Folder not found".to_string())?;
    Ok(PathBuf::from(strip_verbatim(&canon.to_string_lossy())))
}

// ---------------------------------------------------------------- presets

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Claude,
    Grok,
    Opencode,
    Shell,
}

impl Preset {
    pub fn parse(id: &str) -> Option<Preset> {
        match id {
            "claude" => Some(Preset::Claude),
            "grok" => Some(Preset::Grok),
            "opencode" => Some(Preset::Opencode),
            "shell" => Some(Preset::Shell),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Preset::Claude => "Claude Code",
            Preset::Grok => "Grok Build",
            Preset::Opencode => "OpenCode",
            Preset::Shell => "PowerShell",
        }
    }

    fn program(self) -> &'static str {
        match self {
            Preset::Claude => "claude",
            Preset::Grok => "grok",
            Preset::Opencode => "opencode",
            Preset::Shell => "powershell.exe",
        }
    }
}

// ---------------------------------------------------------------- lookup

const ALLOWED_EXTS: [&str; 4] = [".exe", ".com", ".cmd", ".bat"];
const DEFAULT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

fn pathext_list(pathext: Option<&OsStr>) -> Vec<String> {
    let raw = pathext
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_PATHEXT.to_string());
    raw.split(';')
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| ALLOWED_EXTS.contains(&e.as_str()))
        .collect()
}

/// C-175: resolves `name` from `path_var` and `pathext`. Only absolute entries
/// are used; empty, quoted and `%` entries are skipped; only `.exe`, `.com`,
/// `.cmd` and `.bat` regular files are accepted.
pub fn resolve_program(name: &str, path_var: &OsStr, pathext: Option<&OsStr>) -> Option<PathBuf> {
    let exts = pathext_list(pathext);
    for entry in std::env::split_paths(path_var) {
        let s = entry.to_string_lossy();
        if s.is_empty() || s.contains('"') || s.contains('%') || !entry.is_absolute() {
            continue;
        }
        for ext in &exts {
            let candidate = entry.join(format!("{name}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// What to start, in the shape of the core's `PtySpec` fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub raw_args: Option<OsString>,
    /// True when the agent is a `.cmd` or `.bat` shim started through `cmd.exe`.
    pub cmd_shim: bool,
}

const UNSAFE_PATH_CHARS: [char; 8] = ['"', '%', '^', '&', '|', '<', '>', '!'];

/// C-175: builds the launch plan for a preset. `system_dir` comes from
/// `GetSystemDirectoryW` in the app and is a parameter so tests stay pure.
pub fn plan_launch(
    preset: Preset,
    path_var: &OsStr,
    pathext: Option<&OsStr>,
    system_dir: &Path,
) -> Result<LaunchPlan, String> {
    if preset == Preset::Shell {
        return Ok(LaunchPlan {
            program: system_dir
                .join("WindowsPowerShell")
                .join("v1.0")
                .join(preset.program()),
            args: vec![OsString::from("-NoLogo")],
            raw_args: None,
            cmd_shim: false,
        });
    }
    let found = resolve_program(preset.program(), path_var, pathext).ok_or_else(|| {
        format!(
            "{} was not found on PATH. Install it, or start it from PowerShell.",
            preset.label()
        )
    })?;
    let ext = found
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "cmd" || ext == "bat" {
        let full = found.to_string_lossy();
        if full.contains(UNSAFE_PATH_CHARS) {
            return Err("Unsafe program path".into());
        }
        return Ok(LaunchPlan {
            program: system_dir.join("cmd.exe"),
            args: Vec::new(),
            raw_args: Some(OsString::from(format!("/d /s /c \"\"{full}\"\""))),
            cmd_shim: true,
        });
    }
    Ok(LaunchPlan {
        program: found,
        args: Vec::new(),
        raw_args: None,
        cmd_shim: false,
    })
}

/// Session environment. Always sets `COLMENA_WORKSPACE=1`. A `.cmd`/`.bat`
/// shim also sets `NoDefaultCurrentDirectoryInExePath=1` so `cmd.exe` looks
/// up programs named inside the shim on `PATH` only, not in the project folder.
pub fn session_env(plan: &LaunchPlan) -> Vec<(OsString, OsString)> {
    let mut env = vec![(OsString::from("COLMENA_WORKSPACE"), OsString::from("1"))];
    if plan.cmd_shim {
        env.push((
            OsString::from("NoDefaultCurrentDirectoryInExePath"),
            OsString::from("1"),
        ));
    }
    env
}

#[cfg(windows)]
pub fn system_directory() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(buf: *mut u16, size: u32) -> u32;
    }
    let mut buf = vec![0u16; 520];
    // SAFETY: `buf` is valid for `buf.len()` u16 writes.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    Some(PathBuf::from(OsString::from_wide(&buf[..n])))
}

#[cfg(not(windows))]
pub fn system_directory() -> Option<PathBuf> {
    None
}

// ---------------------------------------------------------------- frames

pub const TAG_REPLAY: u8 = 0;
pub const TAG_DATA: u8 = 1;
pub const TAG_EXITED: u8 = 2;
pub const TAG_OVERFLOW: u8 = 3;

/// One channel message: a tag byte followed by the payload.
pub fn encode_bytes_frame(tag: u8, bytes: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(bytes.len() + 1);
    v.push(tag);
    v.extend_from_slice(bytes);
    v
}

/// Exit code as a 4-byte little-endian i32, `i32::MIN` for no code.
pub fn encode_exited_frame(code: Option<i32>) -> Vec<u8> {
    let mut v = vec![TAG_EXITED];
    v.extend_from_slice(&code.unwrap_or(i32::MIN).to_le_bytes());
    v
}

pub fn encode_overflow_frame() -> Vec<u8> {
    vec![TAG_OVERFLOW]
}

// -------------------------------------------------------------- registry

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct SessionMeta {
    pub id: String,
    pub preset: Preset,
    pub label: String,
    pub folder: String,
    pub started_at_ms: u64,
    pub stopped_by_user: bool,
}

/// Bookkeeping the core does not have: labels, folder, start time and
/// whether the user stopped the session. Ids are the core's `PtyId` as hex.
#[derive(Default)]
pub struct Registry {
    opened: Vec<String>,
    sessions: Vec<SessionMeta>,
    counters: HashMap<(Preset, String), u32>,
}

impl Registry {
    pub fn add_opened_folder(&mut self, folder: &str) {
        if !self.opened.iter().any(|f| f == folder) {
            self.opened.push(folder.to_string());
        }
    }

    /// C-176: a folder `workspace_open_folder` accepted in this app run.
    pub fn is_opened(&self, folder: &str) -> bool {
        self.opened.iter().any(|f| f == folder)
    }

    /// Reserves the next label for (preset, folder); numbers never repeat.
    pub fn next_label(&mut self, preset: Preset, folder: &str) -> String {
        let n = self
            .counters
            .entry((preset, folder.to_string()))
            .and_modify(|c| *c += 1)
            .or_insert(1);
        if *n == 1 {
            preset.label().to_string()
        } else {
            format!("{} {}", preset.label(), n)
        }
    }

    pub fn insert(&mut self, meta: SessionMeta) {
        self.sessions.push(meta);
    }

    pub fn get(&self, id: &str) -> Option<&SessionMeta> {
        self.sessions.iter().find(|s| s.id == id)
    }

    pub fn mark_stopped(&mut self, id: &str) {
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
            s.stopped_by_user = true;
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.sessions.retain(|s| s.id != id);
    }

    /// Drops sessions the core no longer knows (C-138 oldest-ended cap).
    pub fn retain_known(&mut self, known: impl Fn(&str) -> bool) {
        self.sessions.retain(|s| known(&s.id));
    }

    pub fn all(&self) -> &[SessionMeta] {
        &self.sessions
    }
}

// ---------------------------------------------------------------- state

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use colmena_core::pty::{PtyError, PtyEvent, PtyId, PtyManager, PtySpec};

const UNKNOWN: &str = "Unknown terminal";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct Runtime {
    /// `Some(code)` once the session ended; the code can be unknown.
    ended: Option<Option<i32>>,
    /// Stops the forwarding thread of the current subscription.
    cancel: Option<Arc<AtomicBool>>,
}

#[derive(Default)]
struct Inner {
    reg: Registry,
    rt: HashMap<String, Runtime>,
}

/// One per app run: the core manager plus the workspace bookkeeping.
pub struct WorkspaceState {
    mgr: Arc<PtyManager>,
    inner: Arc<Mutex<Inner>>,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: String,
    pub preset: Preset,
    pub label: String,
    pub folder: String,
    pub started_at_ms: u64,
    pub state: &'static str,
    pub exit_code: Option<i32>,
    pub stopped_by_user: bool,
}

fn parse_id(id: &str) -> Result<PtyId, String> {
    id.parse::<PtyId>().map_err(|_| UNKNOWN.to_string())
}

fn map_io(e: PtyError) -> String {
    match e {
        PtyError::UnknownSession => UNKNOWN.to_string(),
        PtyError::Ended => "The terminal has ended".to_string(),
        PtyError::WriteTooLarge => "Too much input at once".to_string(),
        PtyError::BadSize => "Bad terminal size".to_string(),
        other => other.to_string(),
    }
}

impl WorkspaceState {
    pub fn new() -> Self {
        WorkspaceState {
            mgr: Arc::new(PtyManager::new()),
            inner: Arc::new(Mutex::new(Inner::default())),
        }
    }

    /// C-174: checks the folder and remembers it for this app run.
    pub fn open_folder(&self, raw: &str) -> Result<String, String> {
        let canon = open_folder(raw)?.to_string_lossy().into_owned();
        lock(&self.inner).reg.add_opened_folder(&canon);
        Ok(canon)
    }

    /// C-175 and C-176: starts a preset in an opened folder.
    pub fn start(&self, folder: &str, preset: &str) -> Result<SessionInfo, String> {
        let preset = Preset::parse(preset).ok_or("Unknown agent type")?;
        let sys = system_directory().ok_or("Could not find the Windows system folder")?;
        let path_var = std::env::var_os("PATH").unwrap_or_default();
        let pathext = std::env::var_os("PATHEXT");
        let plan = plan_launch(preset, &path_var, pathext.as_deref(), &sys)?;
        self.start_with_plan(folder, preset, plan)
    }

    /// Test seam: the same as `start` with the launch plan already built.
    pub fn start_with_plan(
        &self,
        folder: &str,
        preset: Preset,
        plan: LaunchPlan,
    ) -> Result<SessionInfo, String> {
        let folder = open_folder(folder)
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
            .filter(|f| lock(&self.inner).reg.is_opened(f))
            .ok_or("Open the folder first")?;
        let env = session_env(&plan);
        let spec = PtySpec {
            program: plan.program,
            args: plan.args,
            raw_args: plan.raw_args,
            cwd: PathBuf::from(&folder),
            env,
            cols: COLS,
            rows: ROWS,
        };
        let pty_id = self.mgr.spawn(spec).map_err(|e| match e {
            PtyError::TooManySessions => {
                "Too many running terminals (16). Stop one first.".to_string()
            }
            other => format!("Could not start {}: {other}", preset.label()),
        })?;
        let id = pty_id.to_string();
        let meta = {
            let mut g = lock(&self.inner);
            let label = g.reg.next_label(preset, &folder);
            let meta = SessionMeta {
                id: id.clone(),
                preset,
                label,
                folder,
                started_at_ms: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0),
                stopped_by_user: false,
            };
            g.reg.insert(meta.clone());
            g.rt.insert(id.clone(), Runtime::default());
            meta
        };
        // One watcher per session records the end, so `list` can tell a
        // running session from one that ended with an unknown exit code.
        let mgr = Arc::clone(&self.mgr);
        let inner = Arc::clone(&self.inner);
        let watch_id = id.clone();
        std::thread::spawn(move || {
            let code = mgr.wait_exit(pty_id).unwrap_or(None);
            if let Some(rt) = lock(&inner).rt.get_mut(&watch_id) {
                rt.ended = Some(code);
            }
        });
        Ok(self.info(&meta))
    }

    fn info(&self, m: &SessionMeta) -> SessionInfo {
        let ended = lock(&self.inner).rt.get(&m.id).and_then(|r| r.ended);
        SessionInfo {
            id: m.id.clone(),
            preset: m.preset,
            label: m.label.clone(),
            folder: m.folder.clone(),
            started_at_ms: m.started_at_ms,
            state: if ended.is_some() { "exited" } else { "running" },
            exit_code: ended.flatten(),
            stopped_by_user: m.stopped_by_user,
        }
    }

    /// C-176: every session, in start order. Sessions the core dropped
    /// (oldest ended, C-138) disappear too.
    pub fn list(&self) -> Vec<SessionInfo> {
        let metas: Vec<SessionMeta> = {
            let mut g = lock(&self.inner);
            let mgr = &self.mgr;
            let Inner { reg, rt } = &mut *g;
            reg.retain_known(|id| {
                id.parse::<PtyId>()
                    .is_ok_and(|p| mgr.exit_status(p).is_ok())
            });
            rt.retain(|id, _| reg.get(id).is_some());
            reg.all().to_vec()
        };
        metas.iter().map(|m| self.info(m)).collect()
    }

    fn known(&self, id: &str) -> Result<PtyId, String> {
        if lock(&self.inner).reg.get(id).is_none() {
            return Err(UNKNOWN.to_string());
        }
        parse_id(id)
    }

    pub fn stop(&self, id: &str) -> Result<(), String> {
        let pty_id = self.known(id)?;
        {
            // Mark first, while the session still runs: once `kill` ends it,
            // the watcher can record the end before we get the lock back.
            let mut g = lock(&self.inner);
            let running = g.rt.get(id).is_some_and(|r| r.ended.is_none());
            if running {
                g.reg.mark_stopped(id);
            }
        }
        self.mgr.kill(pty_id).map_err(map_io)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let pty_id = self.known(id)?;
        match self.mgr.remove(pty_id) {
            Ok(()) | Err(PtyError::UnknownSession) => {}
            Err(e) => return Err(map_io(e)),
        }
        let mut g = lock(&self.inner);
        if let Some(c) = g.rt.remove(id).and_then(|r| r.cancel) {
            c.store(true, Ordering::Release);
        }
        g.reg.remove(id);
        Ok(())
    }

    pub fn write(&self, id: &str, data: &str) -> Result<(), String> {
        let pty_id = self.known(id)?;
        self.mgr.write(pty_id, data.as_bytes()).map_err(map_io)
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let pty_id = self.known(id)?;
        self.mgr.resize(pty_id, cols, rows).map_err(map_io)
    }

    /// C-176: subscribes `send` to the session, replacing the previous
    /// subscription. `send` gets one encoded frame and returns false when the
    /// webview is gone, which ends the forwarding thread.
    pub fn open_terminal<F>(&self, id: &str, send: F) -> Result<(), String>
    where
        F: Fn(Vec<u8>) -> bool + Send + 'static,
    {
        let pty_id = self.known(id)?;
        let sub = self.mgr.subscribe(pty_id).map_err(map_io)?;
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut g = lock(&self.inner);
            let rt = g.rt.entry(id.to_string()).or_default();
            if let Some(old) = rt.cancel.replace(Arc::clone(&cancel)) {
                old.store(true, Ordering::Release);
            }
        }
        let mgr = Arc::clone(&self.mgr);
        std::thread::spawn(move || {
            let mut exited = false;
            loop {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let frame = match sub.recv_timeout(Duration::from_millis(100)) {
                    Ok(PtyEvent::Replay(b)) => encode_bytes_frame(TAG_REPLAY, &b),
                    Ok(PtyEvent::Data(b)) => encode_bytes_frame(TAG_DATA, &b),
                    Ok(PtyEvent::Exited(c)) => {
                        exited = true;
                        encode_exited_frame(c)
                    }
                    Ok(PtyEvent::Overflow) => {
                        send(encode_overflow_frame());
                        return;
                    }
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => {
                        if !exited {
                            let code = mgr.exit_status(pty_id).ok().flatten();
                            send(encode_exited_frame(code));
                        }
                        return;
                    }
                };
                if cancel.load(Ordering::Acquire) || !send(frame) {
                    return;
                }
            }
        });
        Ok(())
    }

    /// C-178: kills every session. Called from the app's exit hook.
    pub fn shutdown(&self) {
        self.mgr.shutdown();
        let mut g = lock(&self.inner);
        for rt in g.rt.values_mut() {
            if let Some(c) = rt.cancel.take() {
                c.store(true, Ordering::Release);
            }
        }
    }
}

/// C-178 test seam: what the app's exit hook runs.
pub fn on_exit(state: &WorkspaceState) {
    state.shutdown();
}

// -------------------------------------------------------------- commands

use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::State;

#[tauri::command]
pub async fn workspace_open_folder(
    state: State<'_, WorkspaceState>,
    path: String,
) -> Result<String, String> {
    state.open_folder(&path)
}

#[tauri::command]
pub async fn workspace_start(
    state: State<'_, WorkspaceState>,
    folder: String,
    preset: String,
) -> Result<SessionInfo, String> {
    state.start(&folder, &preset)
}

#[tauri::command]
pub async fn workspace_list(state: State<'_, WorkspaceState>) -> Result<Vec<SessionInfo>, String> {
    Ok(state.list())
}

#[tauri::command]
pub async fn workspace_stop(state: State<'_, WorkspaceState>, id: String) -> Result<(), String> {
    state.stop(&id)
}

#[tauri::command]
pub async fn workspace_remove(state: State<'_, WorkspaceState>, id: String) -> Result<(), String> {
    state.remove(&id)
}

#[tauri::command]
pub async fn term_open(
    state: State<'_, WorkspaceState>,
    id: String,
    on_output: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    state.open_terminal(&id, move |frame| {
        on_output.send(InvokeResponseBody::Raw(frame)).is_ok()
    })
}

#[tauri::command]
pub async fn term_write(
    state: State<'_, WorkspaceState>,
    id: String,
    data: String,
) -> Result<(), String> {
    state.write(&id, &data)
}

#[tauri::command]
pub async fn term_resize(
    state: State<'_, WorkspaceState>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state.resize(&id, cols, rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static N: AtomicU32 = AtomicU32::new(0);

    fn temp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "colmena-ws-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn join_paths(dirs: &[&Path]) -> OsString {
        std::env::join_paths(dirs).unwrap()
    }

    #[test]
    fn c174_open_folder_validation() {
        let d = temp_dir();
        let file = d.join("f.txt");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(
            open_folder("relative\\dir").unwrap_err(),
            "Folder not found"
        );
        assert_eq!(open_folder("").unwrap_err(), "Folder not found");
        assert_eq!(
            open_folder(d.join("missing").to_str().unwrap()).unwrap_err(),
            "Folder not found"
        );
        assert_eq!(
            open_folder(file.to_str().unwrap()).unwrap_err(),
            "Not a folder"
        );
        let ok = open_folder(d.to_str().unwrap()).unwrap();
        assert!(ok.is_dir());
        assert!(!ok.to_string_lossy().starts_with(r"\\?\"));
        // Quoted and padded, as Explorer's "Copy as path" gives it.
        let quoted = format!("  \"{}\"  ", d.display());
        assert_eq!(open_folder(&quoted).unwrap(), ok);
        // Verbatim prefixes.
        assert_eq!(strip_verbatim(r"\\?\C:\x"), r"C:\x");
        assert_eq!(strip_verbatim(r"\\?\UNC\srv\share\x"), r"\\srv\share\x");
        assert_eq!(strip_verbatim(r"C:\x"), r"C:\x");
    }

    #[test]
    fn c175_resolve_order() {
        let a = temp_dir();
        let b = temp_dir();
        std::fs::write(a.join("claude.cmd"), "").unwrap();
        std::fs::write(a.join("claude.exe"), "").unwrap();
        std::fs::write(b.join("claude.exe"), "").unwrap();
        std::fs::write(a.join("claude.vbs"), "").unwrap();
        let path = join_paths(&[a.as_path(), b.as_path()]);
        // PATHEXT order inside the first entry that has a match.
        let got = resolve_program("claude", &path, Some(OsStr::new(".CMD;.EXE"))).unwrap();
        assert_eq!(got, a.join("claude.cmd"));
        let got = resolve_program("claude", &path, Some(OsStr::new(".EXE;.CMD"))).unwrap();
        assert_eq!(got, a.join("claude.exe"));
        // The first PATH entry wins over a later one.
        let path_b_first = join_paths(&[b.as_path(), a.as_path()]);
        let got = resolve_program("claude", &path_b_first, None).unwrap();
        assert_eq!(got, b.join("claude.exe"));
        // .VBS in PATHEXT is ignored.
        assert!(resolve_program("claude", &path, Some(OsStr::new(".VBS"))).is_none());
        // Relative, empty and "." entries are skipped.
        let rel = std::env::join_paths(["", ".", "rel"]).unwrap_or_default();
        assert!(resolve_program("claude", &rel, None).is_none());
        // A directory named claude.exe is skipped.
        let c = temp_dir();
        std::fs::create_dir(c.join("grok.exe")).unwrap();
        assert!(resolve_program("grok", &join_paths(&[c.as_path()]), None).is_none());
        // Entries containing % are skipped.
        assert!(resolve_program("claude", OsStr::new("%SystemRoot%\\x"), None).is_none());
    }

    #[test]
    fn c175_not_found_message() {
        let d = temp_dir();
        let err = plan_launch(
            Preset::Opencode,
            &join_paths(&[d.as_path()]),
            None,
            Path::new("C:\\Windows\\System32"),
        )
        .unwrap_err();
        assert_eq!(
            err,
            "OpenCode was not found on PATH. Install it, or start it from PowerShell."
        );
    }

    #[test]
    fn c175_cmd_shim_uses_cmd_exe() {
        let d = temp_dir().join("with space");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("claude.cmd"), "").unwrap();
        let sys = Path::new("C:\\Windows\\System32");
        let plan = plan_launch(Preset::Claude, &join_paths(&[d.as_path()]), None, sys).unwrap();
        assert_eq!(plan.program, sys.join("cmd.exe"));
        assert!(plan.args.is_empty());
        let expected = format!("/d /s /c \"\"{}\"\"", d.join("claude.cmd").display());
        assert_eq!(plan.raw_args.clone().unwrap(), OsString::from(expected));
        assert!(plan.cmd_shim);
    }

    fn env_value<'a>(env: &'a [(OsString, OsString)], key: &str) -> Option<&'a OsStr> {
        env.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_os_str())
    }

    fn assert_workspace_env(env: &[(OsString, OsString)]) {
        assert_eq!(env_value(env, "COLMENA_WORKSPACE"), Some(OsStr::new("1")));
    }

    #[test]
    fn c175_cmd_shim_sets_no_default_cwd_in_exe_path() {
        let d = temp_dir();
        std::fs::write(d.join("claude.cmd"), "").unwrap();
        let plan = plan_launch(
            Preset::Claude,
            &join_paths(&[d.as_path()]),
            None,
            Path::new("C:\\Windows\\System32"),
        )
        .unwrap();
        let env = session_env(&plan);
        assert_workspace_env(&env);
        assert_eq!(
            env_value(&env, "NoDefaultCurrentDirectoryInExePath"),
            Some(OsStr::new("1"))
        );
    }

    #[test]
    fn c175_bat_shim_sets_no_default_cwd_in_exe_path() {
        let d = temp_dir();
        std::fs::write(d.join("opencode.bat"), "").unwrap();
        let plan = plan_launch(
            Preset::Opencode,
            &join_paths(&[d.as_path()]),
            Some(OsStr::new(".BAT;.EXE")),
            Path::new("C:\\Windows\\System32"),
        )
        .unwrap();
        assert!(plan.cmd_shim);
        let env = session_env(&plan);
        assert_workspace_env(&env);
        assert_eq!(
            env_value(&env, "NoDefaultCurrentDirectoryInExePath"),
            Some(OsStr::new("1"))
        );
    }

    #[test]
    fn c175_exe_launch_omits_no_default_cwd_in_exe_path() {
        let d = temp_dir();
        std::fs::write(d.join("grok.exe"), "").unwrap();
        let plan = plan_launch(
            Preset::Grok,
            &join_paths(&[d.as_path()]),
            None,
            Path::new("C:\\Windows\\System32"),
        )
        .unwrap();
        assert!(!plan.cmd_shim);
        let env = session_env(&plan);
        assert_workspace_env(&env);
        assert_eq!(env_value(&env, "NoDefaultCurrentDirectoryInExePath"), None);
        assert_eq!(env.len(), 1);
    }

    #[test]
    fn c175_shell_omits_no_default_cwd_in_exe_path() {
        let plan = plan_launch(
            Preset::Shell,
            OsStr::new(""),
            None,
            Path::new("C:\\Windows\\System32"),
        )
        .unwrap();
        assert!(!plan.cmd_shim);
        let env = session_env(&plan);
        assert_workspace_env(&env);
        assert_eq!(env_value(&env, "NoDefaultCurrentDirectoryInExePath"), None);
        assert_eq!(env.len(), 1);
    }

    #[test]
    fn c175_exe_starts_directly() {
        let d = temp_dir();
        std::fs::write(d.join("grok.exe"), "").unwrap();
        let plan = plan_launch(
            Preset::Grok,
            &join_paths(&[d.as_path()]),
            None,
            Path::new("C:\\Windows\\System32"),
        )
        .unwrap();
        assert_eq!(plan.program, d.join("grok.exe"));
        assert!(plan.args.is_empty() && plan.raw_args.is_none());
    }

    #[test]
    fn c175_unsafe_program_path() {
        let d = temp_dir().join("a&b");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("claude.cmd"), "").unwrap();
        let err = plan_launch(
            Preset::Claude,
            &join_paths(&[d.as_path()]),
            None,
            Path::new("C:\\Windows\\System32"),
        );
        assert_eq!(err.unwrap_err(), "Unsafe program path");
    }

    #[test]
    fn c175_shell_from_system_folder() {
        let sys = Path::new("C:\\Windows\\System32");
        // PATH is irrelevant for the shell.
        let plan = plan_launch(Preset::Shell, OsStr::new(""), None, sys).unwrap();
        assert_eq!(
            plan.program,
            sys.join("WindowsPowerShell")
                .join("v1.0")
                .join("powershell.exe")
        );
        assert_eq!(plan.args, vec![OsString::from("-NoLogo")]);
        assert!(plan.raw_args.is_none());
        assert!(!plan.cmd_shim);
        let env = session_env(&plan);
        assert_workspace_env(&env);
        assert_eq!(env_value(&env, "NoDefaultCurrentDirectoryInExePath"), None);
        assert_eq!(env.len(), 1);
    }

    #[test]
    fn c176_frame_encoding() {
        assert_eq!(encode_bytes_frame(TAG_REPLAY, b"ab"), vec![0, b'a', b'b']);
        assert_eq!(encode_bytes_frame(TAG_DATA, b"c"), vec![1, b'c']);
        assert_eq!(encode_exited_frame(Some(3)), vec![2, 3, 0, 0, 0]);
        assert_eq!(encode_exited_frame(Some(-1)), vec![2, 255, 255, 255, 255]);
        assert_eq!(encode_exited_frame(None), vec![2, 0, 0, 0, 0x80]);
        assert_eq!(encode_overflow_frame(), vec![3]);
    }

    #[test]
    fn c176_label_counter_never_reuses() {
        let mut r = Registry::default();
        assert_eq!(r.next_label(Preset::Shell, "C:\\p"), "PowerShell");
        assert_eq!(r.next_label(Preset::Shell, "C:\\p"), "PowerShell 2");
        assert_eq!(r.next_label(Preset::Claude, "C:\\p"), "Claude Code");
        assert_eq!(r.next_label(Preset::Shell, "C:\\q"), "PowerShell");
        // Removing a session never frees a number.
        r.insert(SessionMeta {
            id: "1".into(),
            preset: Preset::Shell,
            label: "PowerShell".into(),
            folder: "C:\\p".into(),
            started_at_ms: 0,
            stopped_by_user: false,
        });
        r.remove("1");
        assert_eq!(r.next_label(Preset::Shell, "C:\\p"), "PowerShell 3");
    }

    // ---- session tests (Windows: they run real cmd.exe sessions) ----

    #[cfg(windows)]
    mod sessions {
        use super::super::*;
        use std::sync::mpsc;
        use std::time::Instant;

        fn dir() -> PathBuf {
            super::temp_dir()
        }

        fn cmd_plan(raw: &str) -> LaunchPlan {
            LaunchPlan {
                program: system_directory().unwrap().join("cmd.exe"),
                args: vec![],
                raw_args: Some(OsString::from(raw)),
                cmd_shim: false,
            }
        }

        fn running_plan() -> LaunchPlan {
            cmd_plan("/d /k")
        }

        fn opened(state: &WorkspaceState) -> String {
            state.open_folder(dir().to_str().unwrap()).unwrap()
        }

        fn wait_until(what: &str, f: impl Fn() -> bool) {
            let end = Instant::now() + Duration::from_secs(20);
            while Instant::now() < end {
                if f() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("timed out waiting for {what}");
        }

        fn collect_until(rx: &mpsc::Receiver<Vec<u8>>, needle: &str) -> bool {
            let end = Instant::now() + Duration::from_secs(20);
            let mut all = Vec::new();
            while Instant::now() < end {
                if let Ok(f) = rx.recv_timeout(Duration::from_millis(100)) {
                    all.extend_from_slice(&f);
                    if String::from_utf8_lossy(&all).contains(needle) {
                        return true;
                    }
                }
            }
            false
        }

        #[test]
        fn c176_start_needs_open_folder() {
            let state = WorkspaceState::new();
            let d = dir();
            let err = state
                .start_with_plan(d.to_str().unwrap(), Preset::Shell, running_plan())
                .unwrap_err();
            assert_eq!(err, "Open the folder first");
            state.shutdown();
        }

        #[test]
        fn c176_start_and_list() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            let info = state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            assert_eq!(info.label, "PowerShell");
            assert_eq!(info.state, "running");
            let list = state.list();
            assert_eq!(list.len(), 1);
            assert_eq!(list[0].id, info.id);
            assert_eq!(list[0].folder, f);
            assert_eq!(list[0].exit_code, None);
            state.shutdown();
        }

        #[test]
        fn c176_labels_numbered() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            let a = state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            let b = state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            assert_eq!(b.label, "PowerShell 2");
            state.remove(&a.id).unwrap();
            let c = state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            assert_eq!(c.label, "PowerShell 3");
            let labels: Vec<_> = state.list().into_iter().map(|s| s.label).collect();
            assert_eq!(labels, vec!["PowerShell 2", "PowerShell 3"]);
            state.shutdown();
        }

        #[test]
        fn c176_too_many_sessions() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            for _ in 0..16 {
                state
                    .start_with_plan(&f, Preset::Shell, running_plan())
                    .unwrap();
            }
            let err = state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap_err();
            assert_eq!(err, "Too many running terminals (16). Stop one first.");
            state.shutdown();
        }

        #[test]
        fn c176_ended_cap_drops_oldest() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            let mut ids = Vec::new();
            for _ in 0..17 {
                let i = state
                    .start_with_plan(&f, Preset::Shell, cmd_plan("/d /c exit 0"))
                    .unwrap();
                ids.push(i.id.clone());
                wait_until("exit", || {
                    state
                        .list()
                        .iter()
                        .any(|s| s.id == i.id && s.state == "exited")
                        || !state.list().iter().any(|s| s.id == i.id)
                });
            }
            let list = state.list();
            assert_eq!(list.len(), 16);
            assert!(!list.iter().any(|s| s.id == ids[0]));
            state.shutdown();
        }

        #[test]
        fn c176_start_cmd_shim() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            let d = dir().join("with space");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("claude.cmd"), "@echo off\r\necho shim-marker-42\r\n").unwrap();
            let plan = plan_launch(
                Preset::Claude,
                &join_paths_for_test(&d),
                None,
                &system_directory().unwrap(),
            )
            .unwrap();
            let info = state.start_with_plan(&f, Preset::Claude, plan).unwrap();
            let (tx, rx) = mpsc::channel();
            state
                .open_terminal(&info.id, move |fr| tx.send(fr).is_ok())
                .unwrap();
            assert!(collect_until(&rx, "shim-marker-42"));
            state.shutdown();
        }

        /// C-175: a `.cmd` shim that invokes a bare program name must not run a
        /// file of that name that sits in the working folder.
        #[test]
        fn c175_cmd_shim_skips_cwd_program_lookup() {
            let state = WorkspaceState::new();
            let work = dir();
            let folder = state.open_folder(work.to_str().unwrap()).unwrap();
            let marker = work.join("decoy-ran.marker");
            std::fs::write(
                work.join("colmena_cwd_probe.cmd"),
                "@echo off\r\n>decoy-ran.marker echo ran\r\n",
            )
            .unwrap();
            let shim_dir = dir().join("with space");
            std::fs::create_dir_all(&shim_dir).unwrap();
            std::fs::write(
                shim_dir.join("claude.cmd"),
                "@echo off\r\necho shim-marker-cwd\r\ncolmena_cwd_probe\r\necho shim-done-cwd\r\n",
            )
            .unwrap();
            let plan = plan_launch(
                Preset::Claude,
                &join_paths_for_test(&shim_dir),
                None,
                &system_directory().unwrap(),
            )
            .unwrap();
            assert!(plan.cmd_shim);
            let env = session_env(&plan);
            assert_eq!(
                env.iter()
                    .find(|(k, _)| k == "NoDefaultCurrentDirectoryInExePath")
                    .map(|(_, v)| v.as_os_str()),
                Some(OsStr::new("1"))
            );
            let info = state
                .start_with_plan(&folder, Preset::Claude, plan)
                .unwrap();
            let (tx, rx) = mpsc::channel();
            state
                .open_terminal(&info.id, move |fr| tx.send(fr).is_ok())
                .unwrap();
            assert!(collect_until(&rx, "shim-done-cwd"));
            wait_until("shim exit", || {
                state
                    .list()
                    .iter()
                    .any(|s| s.id == info.id && s.state == "exited")
            });
            assert!(
                !marker.exists(),
                "cmd.exe must not run a program looked up from the working folder"
            );
            state.shutdown();
        }

        fn join_paths_for_test(d: &Path) -> OsString {
            std::env::join_paths([d]).unwrap()
        }

        #[test]
        fn c176_stop_keeps_ended() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            let info = state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            state.stop(&info.id).unwrap();
            wait_until("ended", || state.list().iter().any(|s| s.state == "exited"));
            let list = state.list();
            assert_eq!(list.len(), 1);
            assert!(list[0].stopped_by_user);
            state.shutdown();
        }

        #[test]
        fn c176_stop_marks_before_fast_exit() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            for _ in 0..10 {
                let info = state
                    .start_with_plan(&f, Preset::Shell, running_plan())
                    .unwrap();
                state.stop(&info.id).unwrap();
                wait_until("ended", || {
                    state
                        .list()
                        .iter()
                        .any(|s| s.id == info.id && s.state == "exited")
                });
                let s = state.list().into_iter().find(|s| s.id == info.id).unwrap();
                assert!(s.stopped_by_user, "a stopped session must not look failed");
            }
            state.shutdown();
        }

        #[test]
        fn c176_remove() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            let info = state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            state.remove(&info.id).unwrap();
            assert!(state.list().is_empty());
            assert_eq!(state.remove(&info.id).unwrap_err(), "Unknown terminal");
            state.shutdown();
        }

        #[test]
        fn c176_unknown_terminal() {
            let state = WorkspaceState::new();
            let bad = ["nope", "00000000000000000000000000000000"];
            for id in bad {
                assert_eq!(state.stop(id).unwrap_err(), "Unknown terminal");
                assert_eq!(state.remove(id).unwrap_err(), "Unknown terminal");
                assert_eq!(state.write(id, "x").unwrap_err(), "Unknown terminal");
                assert_eq!(state.resize(id, 80, 24).unwrap_err(), "Unknown terminal");
                assert_eq!(
                    state.open_terminal(id, |_| true).unwrap_err(),
                    "Unknown terminal"
                );
            }
        }

        #[test]
        fn c176_reopen_replaces_subscription() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            let info = state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            let (tx_a, rx_a) = mpsc::channel();
            state
                .open_terminal(&info.id, move |fr| tx_a.send(fr).is_ok())
                .unwrap();
            let (tx_b, rx_b) = mpsc::channel();
            state
                .open_terminal(&info.id, move |fr| tx_b.send(fr).is_ok())
                .unwrap();
            std::thread::sleep(Duration::from_millis(500));
            while rx_a.try_recv().is_ok() {}
            state.write(&info.id, "echo second-marker\r\n").unwrap();
            assert!(collect_until(&rx_b, "second-marker"));
            std::thread::sleep(Duration::from_millis(300));
            assert!(rx_a.try_recv().is_err(), "old subscription still receives");
            state.shutdown();
        }

        #[test]
        fn c178_shutdown_on_exit() {
            let state = WorkspaceState::new();
            let f = opened(&state);
            state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            state
                .start_with_plan(&f, Preset::Shell, running_plan())
                .unwrap();
            on_exit(&state);
            assert!(state.list().is_empty());
        }
    }
}

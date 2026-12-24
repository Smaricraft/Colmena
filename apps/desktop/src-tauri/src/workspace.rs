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
        });
    }
    Ok(LaunchPlan {
        program: found,
        args: Vec::new(),
        raw_args: None,
    })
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
        assert_eq!(plan.raw_args.unwrap(), OsString::from(expected));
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
        // `&` is not a legal character in some file systems; only assert when
        // the folder could be created.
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
    fn c176_labels_numbered() {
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
}

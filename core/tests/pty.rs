//! Real-process tests for `colmena_core::pty` (feature 014, C-135 to C-139).
//!
//! The helper program is the `pty_helper` example, built by `cargo test`.
//! Tests search the output for marker text and never compare exact bytes,
//! because ConPTY redraws and adds its own control sequences (decision 0005).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use colmena_core::pty::{PtyError, PtyEvent, PtyId, PtyManager, PtySpec, Subscription};

const WAIT: Duration = Duration::from_secs(30);

fn helper() -> PathBuf {
    let name = if cfg!(windows) {
        "pty_helper.exe"
    } else {
        "pty_helper"
    };
    // `cargo test` puts the example next to the test binary's `deps` folder
    // (the exact place depends on the cargo build layout), so look upwards.
    let exe = std::env::current_exe().unwrap();
    exe.ancestors()
        .map(|dir| dir.join("examples").join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| {
            panic!(
                "{name} not found near {}: run `cargo test -p colmena-core`",
                exe.display()
            )
        })
}

fn spec(args: &[&str]) -> PtySpec {
    PtySpec {
        program: helper(),
        args: args.iter().map(OsString::from).collect(),
        raw_args: None,
        cwd: std::env::temp_dir(),
        env: vec![],
        cols: 100,
        rows: 30,
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("colmena-pty-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Everything a subscription yields until `needle` shows up. Like the terminal
/// on screen, it answers the cursor position query (C-137) that ConPTY sends.
fn read_until(mgr: &PtyManager, id: PtyId, sub: &Subscription, needle: &str) -> String {
    let mut all = Vec::new();
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        match sub.recv_timeout(Duration::from_millis(100)) {
            Ok(PtyEvent::Replay(b) | PtyEvent::Data(b)) => {
                if b.windows(4).any(|w| w == b"\x1b[6n") {
                    let _ = mgr.write(id, b"\x1b[1;1R");
                }
                all.extend(b)
            }
            Ok(PtyEvent::Exited(_) | PtyEvent::Overflow) => break,
            Err(_) => {}
        }
        if String::from_utf8_lossy(&all).contains(needle) {
            break;
        }
    }
    let text = String::from_utf8_lossy(&all).into_owned();
    assert!(text.contains(needle), "never saw {needle:?} in {text:?}");
    text
}

/// The replay of an ended session.
fn replay_text(mgr: &PtyManager, id: PtyId) -> String {
    let sub = mgr.subscribe(id).unwrap();
    match sub.recv_timeout(WAIT).unwrap() {
        PtyEvent::Replay(b) => String::from_utf8_lossy(&b).into_owned(),
        other => panic!("expected Replay, got {other:?}"),
    }
}

#[cfg(windows)]
fn alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: plain Win32 calls; the handle is closed before returning.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        ok && code == STILL_ACTIVE as u32
    }
}

#[cfg(windows)]
fn number_after(text: &str, key: &str) -> u32 {
    let start = text
        .find(key)
        .unwrap_or_else(|| panic!("no {key} in {text:?}"))
        + key.len();
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap()
}

#[cfg(windows)]
fn wait_dead(pid: u32) {
    let end = Instant::now() + WAIT;
    while alive(pid) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!alive(pid), "process {pid} is still alive");
}

// ---- C-135 ------------------------------------------------------------------

#[test]
fn c135_spec_validation() {
    let mgr = PtyManager::new();
    let err = |f: &dyn Fn(&mut PtySpec)| {
        let mut s = spec(&["print", "x"]);
        f(&mut s);
        mgr.spawn(s).unwrap_err()
    };
    assert_eq!(
        err(&|s| s.program = "pty_helper".into()),
        PtyError::BadProgram
    );
    assert_eq!(
        err(&|s| s.program = s.cwd.join("nope-missing.exe")),
        PtyError::BadProgram
    );
    assert_eq!(err(&|s| s.program = s.cwd.clone()), PtyError::BadProgram);
    assert_eq!(err(&|s| s.cwd = "relative".into()), PtyError::BadCwd);
    assert_eq!(
        err(&|s| s.cwd = s.cwd.join("nope-missing-dir")),
        PtyError::BadCwd
    );
    assert_eq!(err(&|s| s.cwd = helper()), PtyError::BadCwd);
    for (cols, rows) in [(19, 30), (501, 30), (100, 4), (100, 201)] {
        assert_eq!(
            err(&|s| {
                s.cols = cols;
                s.rows = rows
            }),
            PtyError::BadSize
        );
    }
    for (k, v) in [("", "v"), ("A=B", "v"), ("A\0B", "v"), ("A", "v\0w")] {
        assert_eq!(
            err(&|s| s.env = vec![(k.into(), v.into())]),
            PtyError::BadEnv,
            "{k:?}={v:?}"
        );
    }
    assert_eq!(err(&|s| s.args = vec!["a\0b".into()]), PtyError::BadArgs);
    // `raw_args` needs Windows and no `args`.
    assert_eq!(
        err(&|s| {
            s.raw_args = Some("x".into());
            s.args = vec!["y".into()]
        }),
        PtyError::BadArgs
    );
    #[cfg(not(windows))]
    assert_eq!(
        err(&|s| {
            s.args = vec![];
            s.raw_args = Some("x".into())
        }),
        PtyError::BadArgs
    );
    // The edges of the ranges are accepted.
    for (cols, rows) in [(20, 5), (500, 200)] {
        let mut s = spec(&["print", "edge"]);
        s.cols = cols;
        s.rows = rows;
        let id = mgr.spawn(s).unwrap();
        mgr.remove(id).unwrap();
    }
}

/// `spec.env` overrides a variable the app itself has, on the `portable-pty`
/// path and, on Windows, on the `raw_args` path.
#[test]
fn c135_env_overrides_inherited() {
    // SAFETY: only this test touches this variable, and it is set before any
    // session of this test starts.
    unsafe { std::env::set_var("COLMENA_INHERITED_VAR", "from the app") };
    let mgr = PtyManager::new();
    let mut s = spec(&["info", "COLMENA_INHERITED_VAR"]);
    let id = mgr.spawn(s.clone()).unwrap();
    let sub = mgr.subscribe(id).unwrap();
    read_until(&mgr, id, &sub, "VAR=[from the app]");
    s.env = vec![("COLMENA_INHERITED_VAR".into(), "from the spec".into())];
    let id = mgr.spawn(s).unwrap();
    let sub = mgr.subscribe(id).unwrap();
    read_until(&mgr, id, &sub, "VAR=[from the spec]");

    #[cfg(windows)]
    {
        let system = std::env::var_os("SystemRoot").unwrap();
        let mut s = spec(&[]);
        s.program = Path::new(&system).join("System32").join("cmd.exe");
        s.raw_args = Some("/d /s /c \"echo VAR=[%COLMENA_INHERITED_VAR%]\"".into());
        // The name differs in case on purpose: Windows compares keys without it.
        s.env = vec![("colmena_inherited_var".into(), "raw spec".into())];
        let id = mgr.spawn(s).unwrap();
        let sub = mgr.subscribe(id).unwrap();
        read_until(&mgr, id, &sub, "VAR=[raw spec]");
    }
}

#[cfg(windows)]
#[test]
fn c135_batch_files_rejected() {
    let dir = temp_dir("batch");
    let mgr = PtyManager::new();
    for name in ["a.bat", "b.CMD", "c.Bat"] {
        let path = dir.join(name);
        std::fs::write(&path, "@echo off\r\n").unwrap();
        let mut s = spec(&[]);
        s.program = path;
        assert_eq!(mgr.spawn(s), Err(PtyError::BadProgram), "{name}");
    }
    // Windows turns `x.cmd.` and `x.cmd ` back into `x.cmd`, so they start the
    // same batch file; `x.cmd:stream` is an alternate data stream of it.
    let real = dir.join("x.cmd");
    std::fs::write(&real, "@echo off\r\n").unwrap();
    std::fs::write(dir.join("x.cmd:stream"), "data").unwrap();
    for name in ["x.cmd.", "x.cmd ", "X.CMD.", "x.cmd. .", "x.cmd:stream"] {
        let mut s = spec(&[]);
        s.program = dir.join(name);
        assert_eq!(mgr.spawn(s), Err(PtyError::BadProgram), "{name:?}");
    }
}

#[test]
fn c135_env_and_cwd() {
    let dir = temp_dir("envcwd").join("work dir");
    std::fs::create_dir_all(&dir).unwrap();
    let mgr = PtyManager::new();
    let mut s = spec(&["info", "COLMENA_TEST_VAR"]);
    s.cwd = dir;
    s.env = vec![("COLMENA_TEST_VAR".into(), "bee hive".into())];
    let id = mgr.spawn(s).unwrap();
    let sub = mgr.subscribe(id).unwrap();
    let text = read_until(&mgr, id, &sub, "VAR=[bee hive]");
    assert!(text.contains("work dir"), "cwd not shown in {text:?}");
}

#[cfg(windows)]
#[test]
fn c135_cmd_shim_through_pty() {
    let dir = temp_dir("shim").join("a folder with space");
    std::fs::create_dir_all(&dir).unwrap();
    let shim = dir.join("shim.cmd");
    std::fs::write(&shim, "@echo off\r\necho ARG=[%~1]\r\n").unwrap();
    let system = std::env::var_os("SystemRoot").unwrap();
    let cmd = Path::new(&system).join("System32").join("cmd.exe");
    let mgr = PtyManager::new();
    let mut s = spec(&[]);
    s.program = cmd;
    // `cmd /d /s /c ""<shim>" "<arg>""`: the outer quotes are stripped by /s.
    s.raw_args = Some(format!("/d /s /c \"\"{}\" \"arg with space\"\"", shim.display()).into());
    let id = mgr.spawn(s).unwrap();
    let sub = mgr.subscribe(id).unwrap();
    read_until(&mgr, id, &sub, "ARG=[arg with space]");
    assert_eq!(mgr.wait_exit(id), Ok(Some(0)));
}

// ---- C-136 ------------------------------------------------------------------

#[test]
fn c136_write_reaches_child() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["echo"])).unwrap();
    let sub = mgr.subscribe(id).unwrap();
    read_until(&mgr, id, &sub, "READY");
    mgr.write(id, b"hello colmena\r\n").unwrap();
    read_until(&mgr, id, &sub, "ECHO:hello colmena");
    mgr.write(id, b"quit\r\n").unwrap();
    assert_eq!(mgr.wait_exit(id), Ok(Some(0)));
}

#[test]
fn c136_write_cap() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["echo"])).unwrap();
    assert_eq!(
        mgr.write(id, &vec![b'a'; 64 * 1024 + 1]),
        Err(PtyError::WriteTooLarge)
    );
    // Exactly 64 KiB is accepted (the child need not read it all).
    mgr.write(id, &vec![b'a'; 1024]).unwrap();
}

#[test]
fn c136_write_after_end() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["print", "bye"])).unwrap();
    mgr.wait_exit(id).unwrap();
    assert_eq!(mgr.write(id, b"x"), Err(PtyError::Ended));
    assert_eq!(
        mgr.resize(id, 90, 20),
        Ok(()),
        "resizing an ended session is ignored"
    );
}

#[test]
fn c136_resize_limits() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["echo"])).unwrap();
    for (cols, rows) in [(19, 30), (501, 30), (100, 4), (100, 201)] {
        assert_eq!(mgr.resize(id, cols, rows), Err(PtyError::BadSize));
    }
    assert_eq!(mgr.resize(id, 120, 40), Ok(()));
    assert_eq!(mgr.resize(id, 20, 5), Ok(()));
}

#[test]
fn c136_unknown_session() {
    let mgr = PtyManager::new();
    let other = PtyManager::new();
    let id = other.spawn(spec(&["print", "x"])).unwrap();
    assert_eq!(mgr.write(id, b"x"), Err(PtyError::UnknownSession));
    assert_eq!(mgr.resize(id, 80, 24), Err(PtyError::UnknownSession));
    assert!(matches!(mgr.subscribe(id), Err(PtyError::UnknownSession)));
    assert_eq!(mgr.exit_status(id), Err(PtyError::UnknownSession));
    assert_eq!(mgr.wait_exit(id), Err(PtyError::UnknownSession));
    assert_eq!(mgr.kill(id), Err(PtyError::UnknownSession));
    assert_eq!(mgr.remove(id), Err(PtyError::UnknownSession));
}

// ---- C-137 ------------------------------------------------------------------

#[test]
fn c137_replay_then_live() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["count", "200", "5"])).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    // Subscribe in the middle of the output.
    let sub = mgr.subscribe(id).unwrap();
    let mut seen = Vec::new();
    let mut index = 0;
    loop {
        match sub.recv_timeout(WAIT).unwrap() {
            PtyEvent::Replay(b) => {
                assert_eq!(index, 0, "Replay must come first and once");
                seen.extend(b);
            }
            PtyEvent::Data(b) => {
                // The screen answers the cursor query, as in a real terminal.
                if b.windows(4).any(|w| w == b"\x1b[6n") {
                    let _ = mgr.write(id, b"\x1b[1;1R");
                }
                seen.extend(b)
            }
            PtyEvent::Exited(code) => {
                assert_eq!(code, Some(0));
                break;
            }
            PtyEvent::Overflow => panic!("overflow"),
        }
        index += 1;
    }
    // What the subscriber saw (replay + live) is exactly what a subscriber
    // that attaches after the end gets in one replay: no gap, no duplicate.
    assert_eq!(seen, replay_text(&mgr, id).into_bytes());
    assert!(String::from_utf8_lossy(&seen).contains("TOK199;"));
}

#[test]
fn c137_no_subscriber_runs_to_exit() {
    let mgr = PtyManager::new();
    let id = mgr
        .spawn(spec(&["print", "MARKER-NOBODY-WATCHING"]))
        .unwrap();
    assert_eq!(mgr.wait_exit(id), Ok(Some(0)));
    assert!(replay_text(&mgr, id).contains("MARKER-NOBODY-WATCHING"));
}

// ---- C-138 ------------------------------------------------------------------

#[test]
fn c138_last_output_not_lost() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["lines", "1000"])).unwrap();
    assert_eq!(mgr.wait_exit(id), Ok(Some(0)));
    let text = replay_text(&mgr, id);
    for i in 1..=1000 {
        assert!(text.contains(&format!("LINE{i:04};")), "lost line {i}");
    }
}

#[test]
fn c138_exit_code() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["print", "x", "7"])).unwrap();
    assert_eq!(mgr.wait_exit(id), Ok(Some(7)));
    assert_eq!(mgr.exit_status(id), Ok(Some(7)));
    let running = mgr.spawn(spec(&["pid"])).unwrap();
    assert_eq!(mgr.exit_status(running), Ok(None));
    mgr.kill(running).unwrap();
    mgr.wait_exit(running).unwrap();
}

#[test]
fn c138_ended_session_replays() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["print", "REPLAY-ME", "3"])).unwrap();
    mgr.wait_exit(id).unwrap();
    let sub = mgr.subscribe(id).unwrap();
    assert!(matches!(
        sub.recv_timeout(WAIT),
        Ok(PtyEvent::Replay(b)) if String::from_utf8_lossy(&b).contains("REPLAY-ME")
    ));
    assert_eq!(sub.recv_timeout(WAIT), Ok(PtyEvent::Exited(Some(3))));
}

#[cfg(windows)]
#[test]
fn c138_kill_ends_grandchildren() {
    let mgr = PtyManager::new();
    let id = mgr.spawn(spec(&["pid", "spawn"])).unwrap();
    let sub = mgr.subscribe(id).unwrap();
    let text = read_until(&mgr, id, &sub, "CHILD=");
    let text = if text.contains("CHILD=") && text[text.find("CHILD=").unwrap()..].contains(';') {
        text
    } else {
        read_until(&mgr, id, &sub, ";")
    };
    let parent = number_after(&text, "PID=");
    let child = number_after(&text, "CHILD=");
    assert!(alive(parent) && alive(child));
    mgr.kill(id).unwrap();
    wait_dead(parent);
    wait_dead(child);
    mgr.wait_exit(id).unwrap();
}

#[cfg(windows)]
#[test]
fn c138_shutdown_kills_all() {
    let mgr = PtyManager::new();
    let mut pids = Vec::new();
    let mut ids = Vec::new();
    for _ in 0..3 {
        let id = mgr.spawn(spec(&["pid"])).unwrap();
        let sub = mgr.subscribe(id).unwrap();
        let text = read_until(&mgr, id, &sub, "PID=");
        let text = if text[text.find("PID=").unwrap()..].contains(';') {
            text
        } else {
            read_until(&mgr, id, &sub, ";")
        };
        pids.push(number_after(&text, "PID="));
        ids.push(id);
    }
    mgr.shutdown();
    for pid in pids {
        wait_dead(pid);
    }
    for id in ids {
        assert_eq!(mgr.exit_status(id), Err(PtyError::UnknownSession));
    }
}

#[cfg(not(windows))]
#[test]
fn c138_shutdown_kills_all() {
    let mgr = PtyManager::new();
    let ids: Vec<_> = (0..3).map(|_| mgr.spawn(spec(&["pid"])).unwrap()).collect();
    mgr.shutdown();
    for id in ids {
        assert_eq!(mgr.exit_status(id), Err(PtyError::UnknownSession));
    }
}

// ---- C-139 ------------------------------------------------------------------

struct Capture(Mutex<String>);

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        let mut text = self.0.lock().unwrap();
        text.push_str(&format!(
            "[{}] {}: {}\n",
            record.level(),
            record.target(),
            record.args()
        ));
    }
    fn flush(&self) {}
}

static CAPTURE: Capture = Capture(Mutex::new(String::new()));

#[test]
fn c139_no_bytes_in_logs() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        log::set_logger(&CAPTURE).unwrap();
        log::set_max_level(log::LevelFilter::Trace);
    });
    let marker = "SECRET-TERMINAL-MARKER-139";
    let mgr = Arc::new(PtyManager::new());
    let id = mgr.spawn(spec(&["print", marker])).unwrap();
    let sub = mgr.subscribe(id).unwrap();
    read_until(&mgr, id, &sub, marker);
    mgr.wait_exit(id).unwrap();
    mgr.remove(id).unwrap();
    let logs = CAPTURE.0.lock().unwrap().clone();
    assert!(
        logs.contains("pty session"),
        "the test logger saw nothing: {logs:?}"
    );
    assert!(!logs.contains(marker), "terminal bytes reached the logs");
}

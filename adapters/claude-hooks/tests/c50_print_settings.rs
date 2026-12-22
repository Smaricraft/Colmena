//! C-50: print-settings JSON and a binary path that contains a space.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use colmena_claude_hooks::settings::{hooks_block, DEFAULT_EVENTS};
use serde_json::Value;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_colmena-hook"))
}

fn run_print(args: &[&str]) -> Value {
    let output = Command::new(bin())
        .args(args)
        .output()
        .expect("run colmena-hook");
    assert!(output.status.success(), "print-settings failed");
    serde_json::from_slice(&output.stdout).expect("print-settings JSON")
}

fn assert_shape(value: &Value, events: &[&str]) {
    let hooks = value
        .get("hooks")
        .and_then(Value::as_object)
        .expect("hooks");
    assert_eq!(hooks.len(), events.len());
    for event in events {
        let groups = hooks
            .get(*event)
            .and_then(Value::as_array)
            .unwrap_or_else(|| panic!("missing {event}"));
        assert_eq!(groups.len(), 1);
        let group = groups[0].as_object().expect("group");
        if matches!(
            *event,
            "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "PermissionRequest"
        ) {
            assert_eq!(group.get("matcher").and_then(Value::as_str), Some("*"));
        }
        let handlers = group
            .get("hooks")
            .and_then(Value::as_array)
            .expect("handlers");
        assert_eq!(handlers.len(), 1);
        assert_eq!(handlers[0]["type"], "command");
        let command = handlers[0]["command"].as_str().expect("command");
        assert!(command.starts_with('"') && command.ends_with('"'));
        assert!(!command.contains('\\'));
    }
}

/// C-50: print-settings emits a valid hooks block, with and without --events,
/// and the quoted command runs in cmd and Git Bash when the path has a space.
#[test]
fn c50_print_settings_is_valid() {
    let all = run_print(&["print-settings"]);
    assert_shape(&all, DEFAULT_EVENTS);

    let limited = run_print(&["print-settings", "--events", "SessionStart,Stop"]);
    assert_shape(&limited, &["SessionStart", "Stop"]);

    let library = hooks_block(&bin(), None);
    assert_shape(&library, DEFAULT_EVENTS);

    let dir = unique_space_dir();
    let copied = dir.join("colmena-hook.exe");
    fs::copy(bin(), &copied).expect("copy hook binary");
    let output = Command::new(&copied)
        .arg("print-settings")
        .output()
        .expect("run copied hook");
    assert!(output.status.success());
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    let command = printed["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .expect("command")
        .to_owned();
    assert!(
        command.contains(' '),
        "command should keep the space: {command}"
    );

    let cmd = run_cmd(&command);
    assert!(
        cmd.status.success(),
        "cmd /c failed: {}",
        String::from_utf8_lossy(&cmd.stderr)
    );
    assert!(cmd.stdout.is_empty());
    assert!(cmd.stderr.is_empty());

    let bash = git_bash();
    let bash_out = Command::new(&bash)
        .args(["-c", &command])
        .output()
        .unwrap_or_else(|err| panic!("run {}: {err}", bash.display()));
    assert!(
        bash_out.status.success(),
        "bash -c failed: {}",
        String::from_utf8_lossy(&bash_out.stderr)
    );
    assert!(bash_out.stdout.is_empty());
    assert!(bash_out.stderr.is_empty());
}

fn unique_space_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("colmena hook {nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_cmd(command: &str) -> std::process::Output {
    let mut cmd = Command::new("cmd");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // `Command` would escape the quotes already present in `command`.
        cmd.raw_arg("/c");
        cmd.raw_arg(command);
    }
    #[cfg(not(windows))]
    {
        cmd.args(["/c", command]);
    }
    cmd.output().expect("cmd /c")
}

fn git_bash() -> PathBuf {
    let candidates = [
        PathBuf::from(r"C:\Program Files\Git\bin\bash.exe"),
        PathBuf::from(r"C:\Program Files (x86)\Git\bin\bash.exe"),
    ];
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("Git Bash bash.exe not found"))
}

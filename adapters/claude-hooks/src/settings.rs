//! `hooks` block for `.claude/settings.json` (C-50).

use std::path::Path;

use serde_json::{json, Map, Value};

/// Named hooks from the C-46 table, in table order.
pub const DEFAULT_EVENTS: &[&str] = &[
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "Notification",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "StopFailure",
];

const TOOL_EVENTS: &[&str] = &[
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
];

/// Parses `--events A,B,…` from the remaining `print-settings` arguments.
pub fn parse_events_arg(args: impl IntoIterator<Item = String>) -> Option<Vec<String>> {
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--events" {
            return args.next().map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .map(ToOwned::to_owned)
                    .collect()
            });
        }
        if let Some(value) = arg.strip_prefix("--events=") {
            return Some(
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .map(ToOwned::to_owned)
                    .collect(),
            );
        }
    }
    None
}

/// Builds the `{"hooks": …}` object. `events` limits the block when set.
pub fn hooks_block(binary: &Path, events: Option<&[String]>) -> Value {
    let command = hook_command(binary);
    let selected: Vec<&str> = match events {
        Some(list) => DEFAULT_EVENTS
            .iter()
            .copied()
            .filter(|name| list.iter().any(|item| item == name))
            .collect(),
        None => DEFAULT_EVENTS.to_vec(),
    };

    let mut hooks = Map::new();
    for event in selected {
        let mut group = Map::new();
        if TOOL_EVENTS.contains(&event) {
            group.insert("matcher".into(), json!("*"));
        }
        group.insert(
            "hooks".into(),
            json!([{ "type": "command", "command": command }]),
        );
        hooks.insert(event.to_owned(), json!([Value::Object(group)]));
    }
    json!({ "hooks": hooks })
}

/// Pretty JSON of [`hooks_block`].
pub fn print_settings_json(binary: &Path, events: Option<&[String]>) -> String {
    serde_json::to_string_pretty(&hooks_block(binary, events)).unwrap_or_else(|_| "{}".into())
}

/// Absolute binary path with forward slashes, in double quotes.
pub fn hook_command(binary: &Path) -> String {
    let absolute = if binary.is_absolute() {
        binary.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(binary))
            .unwrap_or_else(|_| binary.to_path_buf())
    };
    let canonical = std::fs::canonicalize(&absolute).unwrap_or(absolute);
    format!("\"{}\"", slash_command_path(&canonical.to_string_lossy()))
}

/// Turns a filesystem path into the forward-slash form used in `print-settings`.
pub fn slash_command_path(path: &str) -> String {
    let mut path = path.replace('\\', "/");
    if let Some(stripped) = path.strip_prefix("//?/UNC/") {
        path = format!("//{stripped}");
    } else if let Some(stripped) = path.strip_prefix("//?/") {
        path = stripped.to_owned();
    }
    path
}

#[cfg(test)]
mod tests {
    use super::slash_command_path;

    #[test]
    fn unc_verbatim_prefix_keeps_unc_root() {
        assert_eq!(
            slash_command_path(r"\\?\UNC\srv\share\colmena-hook.exe"),
            "//srv/share/colmena-hook.exe"
        );
        assert_eq!(
            slash_command_path(r"\\?\C:\tools\colmena-hook.exe"),
            "C:/tools/colmena-hook.exe"
        );
    }
}

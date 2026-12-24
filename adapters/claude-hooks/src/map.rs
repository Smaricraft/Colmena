//! Hook JSON to contract [`Event`] (C-46, C-47).

use std::fs;
use std::path::{Path, PathBuf};

use colmena_contracts::limits::{MAX_AGENT_ID, MAX_EVENT_TEXT, MAX_LABEL};
use colmena_contracts::{
    parse_event, Activity, AgentKind, AgentRef, Event, EventId, EventKind, EventSource, TaskId,
    Timestamp, SCHEMA_VERSION,
};
use serde::de::IgnoredAny;
use serde::Deserialize;
use url::Url;

/// Largest stdin prefix the mapper reads.
pub const MAX_HOOK_BYTES: usize = 16 * 1024 * 1024;

/// Environment and clock for a deterministic mapping.
#[derive(Debug, Clone)]
pub struct HookEnv {
    /// Value of `COLMENA_TASK`, if set.
    pub task: Option<String>,
    /// Event time.
    pub time: Timestamp,
}

impl HookEnv {
    /// Reads `COLMENA_TASK` and the current time.
    pub fn from_process() -> Self {
        Self {
            task: std::env::var("COLMENA_TASK").ok(),
            time: Timestamp::now(),
        }
    }
}

/// Maps untrusted hook JSON to an event. Invalid input still yields an event
/// that [`parse_event`] accepts.
pub fn map_hook(input: &[u8], env: &HookEnv) -> Event {
    let parsed = parse_input(input);
    let event = build_event(&parsed, env);
    match serde_json::to_string(&event) {
        Ok(json) if parse_event(&json).is_ok() => event,
        _ => fallback_event(env),
    }
}

#[derive(Debug, Default, Deserialize)]
struct HookInput {
    #[serde(default)]
    hook_event_name: Option<String>,
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    agent_id: Option<String>,
    #[serde(default)]
    agent_type: Option<String>,
    #[serde(default)]
    tool_name: Option<String>,
    #[serde(default)]
    tool_input: Option<ToolInput>,
    #[serde(default)]
    notification_type: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    tool_response: Option<IgnoredAny>,
    #[serde(default)]
    #[allow(dead_code)]
    prompt: Option<IgnoredAny>,
    #[serde(default)]
    #[allow(dead_code)]
    message: Option<IgnoredAny>,
    #[serde(default)]
    #[allow(dead_code)]
    transcript_path: Option<IgnoredAny>,
}

#[derive(Debug, Default, Deserialize)]
struct ToolInput {
    #[serde(default)]
    file_path: Option<String>,
    #[serde(default)]
    notebook_path: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    content: Option<IgnoredAny>,
    #[serde(default)]
    #[allow(dead_code)]
    new_string: Option<IgnoredAny>,
    #[serde(default)]
    #[allow(dead_code)]
    old_string: Option<IgnoredAny>,
    #[serde(default)]
    #[allow(dead_code)]
    contents: Option<IgnoredAny>,
}

fn parse_input(input: &[u8]) -> HookInput {
    let capped = if input.len() > MAX_HOOK_BYTES {
        &input[..MAX_HOOK_BYTES]
    } else {
        input
    };
    let mut deserializer = serde_json::Deserializer::from_slice(capped);
    HookInput::deserialize(&mut deserializer).unwrap_or_default()
}

fn build_event(input: &HookInput, env: &HookEnv) -> Event {
    let hook = input
        .hook_event_name
        .as_deref()
        .map(strip_controls)
        .unwrap_or_default();
    let tool_raw = input.tool_name.as_deref().map(strip_controls);
    let tool = tool_raw
        .as_deref()
        .filter(|name| !name.is_empty())
        .map(|name| cut_chars(name, MAX_LABEL));

    let (kind, activity) =
        map_kind_activity(&hook, input.notification_type.as_deref(), tool.as_deref());
    let text = cut_chars(
        &strip_controls(&build_text(&hook, input, tool.as_deref())),
        MAX_EVENT_TEXT,
    );

    let session = session_id(input.session_id.as_deref());
    let parent_base = format!("claude-code:{session}");
    let (agent_id, agent_name, parent_agent) = agent_fields(input, &session, &parent_base);

    let cwd = input.cwd.as_deref().unwrap_or("");
    Event {
        v: SCHEMA_VERSION,
        id: EventId::new(),
        time: env.time.clone(),
        agent: AgentRef {
            id: agent_id,
            kind: AgentKind::ClaudeCode,
            name: agent_name,
        },
        parent_agent,
        source: EventSource::Hook,
        kind,
        tool: match hook.as_str() {
            "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "PermissionRequest" => tool,
            _ => None,
        },
        activity,
        text: if text.is_empty() {
            hook_or_unknown(&hook)
        } else {
            text
        },
        task: env
            .task
            .as_deref()
            .and_then(|task| TaskId::parse(task).ok()),
        branch: read_branch(cwd),
        worktree: worktree_field(cwd),
        criteria: Vec::new(),
        message: None,
    }
}

fn fallback_event(env: &HookEnv) -> Event {
    Event {
        v: SCHEMA_VERSION,
        id: EventId::new(),
        time: env.time.clone(),
        agent: AgentRef {
            id: "claude-code:unknown".into(),
            kind: AgentKind::ClaudeCode,
            name: "Claude Code".into(),
        },
        parent_agent: None,
        source: EventSource::Hook,
        kind: EventKind::Unknown,
        tool: None,
        activity: Activity::Idle,
        text: "unknown".into(),
        task: env
            .task
            .as_deref()
            .and_then(|task| TaskId::parse(task).ok()),
        branch: None,
        worktree: None,
        criteria: Vec::new(),
        message: None,
    }
}

fn map_kind_activity(
    hook: &str,
    notification_type: Option<&str>,
    tool: Option<&str>,
) -> (EventKind, Activity) {
    match hook {
        "SessionStart" => (EventKind::SessionStarted, Activity::Idle),
        "SessionEnd" => (EventKind::SessionEnded, Activity::Idle),
        "UserPromptSubmit" => (EventKind::Note, Activity::Planning),
        "PreToolUse" => (EventKind::ToolStarted, activity_for_tool(tool)),
        "PostToolUse" => (EventKind::ToolFinished, activity_for_tool(tool)),
        "PostToolUseFailure" => (EventKind::Error, Activity::Failed),
        "PermissionRequest" => (EventKind::PermissionRequested, Activity::WaitingPermission),
        "Notification" => {
            let kind = notification_type.map(strip_controls).unwrap_or_default();
            if kind == "permission_prompt" {
                (EventKind::Note, Activity::WaitingPermission)
            } else {
                (EventKind::Note, Activity::Idle)
            }
        }
        "SubagentStart" => (EventKind::SubagentStarted, Activity::Delegating),
        "SubagentStop" => (EventKind::SubagentFinished, Activity::Idle),
        "Stop" => (EventKind::Note, Activity::Idle),
        "StopFailure" => (EventKind::Error, Activity::Failed),
        _ => (EventKind::Unknown, Activity::Idle),
    }
}

fn activity_for_tool(tool: Option<&str>) -> Activity {
    match tool.unwrap_or("") {
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => Activity::Editing,
        "Read" | "Grep" | "Glob" | "LS" | "WebFetch" | "WebSearch" => Activity::Reading,
        "Task" | "Agent" => Activity::Delegating,
        "TodoWrite" => Activity::Planning,
        _ => Activity::Running,
    }
}

fn build_text(hook: &str, input: &HookInput, tool: Option<&str>) -> String {
    match hook {
        "UserPromptSubmit" => "Prompt submitted".into(),
        "Notification" => {
            let kind = input
                .notification_type
                .as_deref()
                .map(strip_controls)
                .unwrap_or_default();
            if kind == "permission_prompt" {
                "Waiting for permission".into()
            } else {
                "Notification".into()
            }
        }
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "PermissionRequest" => {
            tool_text(tool, input.tool_input.as_ref(), input.cwd.as_deref())
        }
        other => hook_or_unknown(other),
    }
}

fn tool_text(tool: Option<&str>, input: Option<&ToolInput>, cwd: Option<&str>) -> String {
    let Some(tool) = tool.filter(|name| !name.is_empty()) else {
        return "tool".into();
    };
    match tool {
        "Edit" | "MultiEdit" | "Write" | "Read" => match input.and_then(|i| i.file_path.as_deref())
        {
            Some(path) if !path.is_empty() => format!("{tool}: {}", display_path(cwd, path)),
            _ => tool.to_owned(),
        },
        "NotebookEdit" => match input.and_then(|i| i.notebook_path.as_deref()) {
            Some(path) if !path.is_empty() => format!("{tool}: {}", display_path(cwd, path)),
            _ => tool.to_owned(),
        },
        "Bash" => bash_text(input.and_then(|i| i.command.as_deref())),
        "WebFetch" => webfetch_text(input.and_then(|i| i.url.as_deref())),
        _ => tool.to_owned(),
    }
}

fn bash_text(command: Option<&str>) -> String {
    let Some(command) = command else {
        return "Bash".into();
    };
    if command.contains("&&")
        || command.contains("||")
        || command.contains(';')
        || command.contains('|')
        || command.contains("$(")
        || command.contains('`')
    {
        return "Bash".into();
    }
    let Some(token) = command.split_whitespace().next() else {
        return "Bash".into();
    };
    if token.contains('"') || token.contains('\'') || token.contains('=') {
        return "Bash".into();
    }
    let stripped = strip_program(token);
    if stripped.contains('=') || !program_ok(&stripped) {
        "Bash".into()
    } else {
        format!("Bash: {stripped}")
    }
}

fn strip_program(token: &str) -> String {
    let name = token.rsplit(['/', '\\']).next().unwrap_or(token);
    if name.len() >= 4 {
        let (head, tail) = name.split_at(name.len() - 4);
        if tail.eq_ignore_ascii_case(".exe") {
            return head.to_owned();
        }
    }
    name.to_owned()
}

fn program_ok(name: &str) -> bool {
    let len = name.chars().count();
    (1..=64).contains(&len)
        && !name.contains('=')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn webfetch_text(raw: Option<&str>) -> String {
    let Some(raw) = raw.filter(|url| !url.is_empty()) else {
        return "WebFetch".into();
    };
    match Url::parse(raw) {
        Ok(url) => match url.host_str() {
            Some(host) if !host.is_empty() => format!("WebFetch: {host}"),
            _ => "WebFetch".into(),
        },
        Err(_) => "WebFetch".into(),
    }
}

fn display_path(cwd: Option<&str>, file: &str) -> String {
    let Some(cwd) = cwd.filter(|value| !value.is_empty()) else {
        return file_name(&normalize_path(file, true));
    };
    let cwd_norm = normalize_path(cwd, true);
    let file_norm = normalize_path(file, false);
    let resolved = if file_norm.absolute {
        normalize_path(file, true)
    } else {
        join_paths(&cwd_norm, &file_norm)
    };
    if is_inside(&cwd_norm, &resolved) {
        relative_to(&cwd_norm, &resolved)
    } else {
        file_name(&resolved)
    }
}

#[derive(Debug, Clone)]
struct NormPath {
    prefix: String,
    parts: Vec<String>,
    absolute: bool,
    unc: bool,
}

fn normalize_path(path: &str, collapse_dotdot: bool) -> NormPath {
    let unified = path.replace('\\', "/");
    let unc = unified.starts_with("//");
    let (prefix, rest, absolute) = if unc {
        let trimmed = unified.trim_start_matches('/');
        let mut bits = trimmed.splitn(3, '/');
        let server = bits.next().unwrap_or("");
        let share = bits.next().unwrap_or("");
        let rest = bits.next().unwrap_or("");
        (format!("//{server}/{share}"), rest.to_owned(), true)
    } else if unified.len() >= 2 && unified.as_bytes()[1] == b':' {
        let drive = unified[..2].to_ascii_lowercase();
        let rest = unified[2..].trim_start_matches('/');
        (drive, rest.to_owned(), true)
    } else if let Some(stripped) = unified.strip_prefix('/') {
        (String::new(), stripped.to_owned(), true)
    } else {
        (String::new(), unified, false)
    };

    let mut parts = Vec::new();
    for part in rest.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if collapse_dotdot {
                parts.pop();
            } else {
                parts.push(part.to_owned());
            }
            continue;
        }
        parts.push(part.to_owned());
    }
    NormPath {
        prefix,
        parts,
        absolute,
        unc,
    }
}

fn join_paths(cwd: &NormPath, rel: &NormPath) -> NormPath {
    let mut parts = cwd.parts.clone();
    for part in &rel.parts {
        if part == ".." {
            parts.pop();
        } else if part != "." {
            parts.push(part.clone());
        }
    }
    NormPath {
        prefix: cwd.prefix.clone(),
        parts,
        absolute: cwd.absolute,
        unc: cwd.unc,
    }
}

fn is_inside(cwd: &NormPath, file: &NormPath) -> bool {
    if cwd.unc != file.unc {
        return false;
    }
    if !eq_ignore_case(&cwd.prefix, &file.prefix) {
        return false;
    }
    if file.parts.len() < cwd.parts.len() {
        return false;
    }
    cwd.parts
        .iter()
        .zip(file.parts.iter())
        .all(|(a, b)| eq_ignore_case(a, b))
}

fn relative_to(cwd: &NormPath, file: &NormPath) -> String {
    let rest = &file.parts[cwd.parts.len()..];
    if rest.is_empty() {
        ".".into()
    } else {
        rest.join("/")
    }
}

fn file_name(path: &NormPath) -> String {
    path.parts
        .last()
        .cloned()
        .unwrap_or_else(|| path.prefix.clone())
}

fn eq_ignore_case(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

fn session_id(raw: Option<&str>) -> String {
    let cleaned = raw.map(strip_controls).unwrap_or_default();
    if cleaned.is_empty() {
        "unknown".into()
    } else {
        cut_chars(&cleaned, MAX_AGENT_ID)
    }
}

fn agent_fields(
    input: &HookInput,
    session: &str,
    parent_base: &str,
) -> (String, String, Option<String>) {
    let agent_id = input
        .agent_id
        .as_deref()
        .map(strip_controls)
        .filter(|id| !id.is_empty());
    if let Some(agent_id) = agent_id {
        let id = cut_chars(&format!("claude-code:{session}:{agent_id}"), MAX_AGENT_ID);
        let name = input
            .agent_type
            .as_deref()
            .map(strip_controls)
            .filter(|name| !name.is_empty())
            .map(|name| cut_chars(&name, 100))
            .unwrap_or_else(|| "subagent".into());
        let parent = cut_chars(parent_base, MAX_AGENT_ID);
        (id, name, Some(parent))
    } else {
        (
            cut_chars(parent_base, MAX_AGENT_ID),
            "Claude Code".into(),
            None,
        )
    }
}

fn worktree_field(cwd: &str) -> Option<String> {
    if cwd.is_empty() || cwd.chars().any(char::is_control) || cwd.chars().count() > MAX_LABEL {
        None
    } else {
        Some(cwd.to_owned())
    }
}

fn read_branch(cwd: &str) -> Option<String> {
    if cwd.is_empty() {
        return None;
    }
    let git = Path::new(cwd).join(".git");
    let git_dir = git_dir_from(&git)?;
    let head = fs::read_to_string(git_dir.join("HEAD")).ok()?;
    let head = head.trim();
    let branch = head.strip_prefix("ref: refs/heads/")?;
    if branch.is_empty()
        || branch.chars().any(char::is_control)
        || branch.chars().count() > MAX_LABEL
    {
        None
    } else {
        Some(branch.to_owned())
    }
}

fn git_dir_from(git: &Path) -> Option<PathBuf> {
    if git.is_dir() {
        return Some(git.to_path_buf());
    }
    if !git.is_file() {
        return None;
    }
    let text = fs::read_to_string(git).ok()?;
    for line in text.lines() {
        let line = line.trim();
        if let Some(dir) = line.strip_prefix("gitdir:") {
            let dir = dir.trim();
            let path = PathBuf::from(dir);
            return Some(if path.is_absolute() {
                path
            } else {
                git.parent().unwrap_or(Path::new(".")).join(path)
            });
        }
    }
    None
}

fn hook_or_unknown(hook: &str) -> String {
    if hook.is_empty() {
        "unknown".into()
    } else {
        cut_chars(hook, MAX_EVENT_TEXT)
    }
}

fn strip_controls(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

fn cut_chars(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

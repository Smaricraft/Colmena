//! Builders shared by the integration tests.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use colmena_contracts::*;

pub const EVENT_ID: &str = "019b4a3e-8c00-7a10-8001-000000000001";
pub const MESSAGE_ID: &str = "019b4a3e-8c00-7a10-8002-000000000002";
pub const OTHER_MESSAGE_ID: &str = "019b4a3e-8c00-7a10-8003-000000000003";
pub const TIME: &str = "2026-12-21T10:00:00.000Z";

pub fn minimal_event() -> Event {
    Event {
        v: SCHEMA_VERSION,
        id: EventId::parse(EVENT_ID).unwrap(),
        time: Timestamp::parse(TIME).unwrap(),
        agent: AgentRef {
            id: "claude-1".into(),
            kind: AgentKind::ClaudeCode,
            name: "Claude".into(),
        },
        parent_agent: None,
        source: EventSource::Hook,
        kind: EventKind::Note,
        tool: None,
        activity: Activity::Idle,
        text: String::new(),
        task: None,
        branch: None,
        worktree: None,
        criteria: Vec::new(),
        message: None,
    }
}

pub fn full_event() -> Event {
    Event {
        parent_agent: Some("claude-0".into()),
        kind: EventKind::ToolStarted,
        tool: Some("Edit".into()),
        activity: Activity::Editing,
        text: "Editing src/event.rs\n\tline 3".into(),
        task: Some(TaskId::parse("002-T1").unwrap()),
        branch: Some("claude/contracts-v1".into()),
        worktree: Some("claude-contracts-v1".into()),
        criteria: vec![
            CriterionId::parse("C-14").unwrap(),
            CriterionId::parse("C-1234").unwrap(),
        ],
        message: Some(MessageId::parse(MESSAGE_ID).unwrap()),
        ..minimal_event()
    }
}

pub fn message(kind: MessageKind) -> Message {
    Message {
        v: SCHEMA_VERSION,
        id: MessageId::parse(MESSAGE_ID).unwrap(),
        time: Timestamp::parse(TIME).unwrap(),
        from: "claude-1".into(),
        to: "cursor-1".into(),
        kind,
        text: "Implement the panel.".into(),
        task: Some(TaskId::parse("005-T1").unwrap()),
        branch: Some("cursor/panel".into()),
        criteria: vec![CriterionId::parse("C-40").unwrap()],
        reply_to: Some(MessageId::parse(OTHER_MESSAGE_ID).unwrap()),
    }
}

/// The event as a JSON value, for tests that break one field.
pub fn event_json() -> serde_json::Value {
    serde_json::to_value(full_event()).unwrap()
}

/// The message as a JSON value, for tests that break one field.
pub fn message_json() -> serde_json::Value {
    serde_json::to_value(message(MessageKind::Order)).unwrap()
}

pub fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every file under `dir`, as paths relative to it, sorted.
pub fn files_under(dir: &Path) -> Vec<PathBuf> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                out.push(path.strip_prefix(base).unwrap().to_path_buf());
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// `(file name, contents)` of every `.json` fixture in `fixtures/<kind>/`.
pub fn fixtures(kind: &str) -> Vec<(String, String)> {
    let dir = crate_dir().join("fixtures").join(kind);
    files_under(&dir)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|p| {
            let contents = std::fs::read_to_string(dir.join(&p)).unwrap();
            (p.to_string_lossy().into_owned(), contents)
        })
        .collect()
}

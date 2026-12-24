//! C-46: hook JSON mapping.

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use colmena_claude_hooks::{map_hook, HookEnv};
use colmena_contracts::{parse_event, Activity, AgentKind, EventKind, EventSource, Timestamp};
use common::*;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn assert_base(event: &colmena_contracts::Event) {
    assert_eq!(event.source, EventSource::Hook);
    assert_eq!(event.agent.kind, AgentKind::ClaudeCode);
    assert_eq!(event.agent.id, "claude-code:sess_abc");
    assert_eq!(event.agent.name, "Claude Code");
    assert_eq!(event.task.as_ref().map(|t| t.as_str()), Some("005-T2a"));
    assert_eq!(event.time.as_str(), "2026-12-22T12:00:00.000Z");
}

/// C-46: SessionStart maps to session_started / idle.
#[test]
fn c46_maps_session_start() {
    let event = map_fixture("session_start.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::SessionStarted);
    assert_eq!(event.activity, Activity::Idle);
    assert_eq!(event.text, "SessionStart");
    assert!(event.tool.is_none());
}

/// C-46: SessionEnd maps to session_ended / idle.
#[test]
fn c46_maps_session_end() {
    let event = map_fixture("session_end.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::SessionEnded);
    assert_eq!(event.activity, Activity::Idle);
    assert_eq!(event.text, "SessionEnd");
}

/// C-46: UserPromptSubmit maps to note / planning and never sends the prompt.
#[test]
fn c46_maps_user_prompt_submit() {
    let event = map_fixture("user_prompt_submit.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::Note);
    assert_eq!(event.activity, Activity::Planning);
    assert_eq!(event.text, "Prompt submitted");
}

/// C-46: PreToolUse maps to tool_started with activity by tool.
#[test]
fn c46_maps_pre_tool_use() {
    let event = map_fixture("pre_tool_use.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::ToolStarted);
    assert_eq!(event.activity, Activity::Editing);
    assert_eq!(event.tool.as_deref(), Some("Edit"));
    assert_eq!(event.text, "Edit: src/main.rs");
}

/// C-46: PostToolUse maps to tool_finished with activity by tool.
#[test]
fn c46_maps_post_tool_use() {
    let event = map_fixture("post_tool_use.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::ToolFinished);
    assert_eq!(event.activity, Activity::Reading);
    assert_eq!(event.tool.as_deref(), Some("Read"));
    assert_eq!(event.text, "Read: README.md");
}

/// C-46: PostToolUseFailure maps to error / failed.
#[test]
fn c46_maps_post_tool_use_failure() {
    let event = map_fixture("post_tool_use_failure.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::Error);
    assert_eq!(event.activity, Activity::Failed);
    assert_eq!(event.tool.as_deref(), Some("Bash"));
    assert_eq!(event.text, "Bash: cargo");
}

/// C-46: PermissionRequest maps to permission_requested / waiting_permission.
#[test]
fn c46_maps_permission_request() {
    let event = map_fixture("permission_request.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::PermissionRequested);
    assert_eq!(event.activity, Activity::WaitingPermission);
    assert_eq!(event.tool.as_deref(), Some("Bash"));
}

/// C-46: Notification permission_prompt maps to note / waiting_permission.
#[test]
fn c46_maps_notification_permission_prompt() {
    let event = map_fixture("notification_permission_prompt.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::Note);
    assert_eq!(event.activity, Activity::WaitingPermission);
    assert_eq!(event.text, "Waiting for permission");
    assert!(event.tool.is_none());
}

/// C-46: other Notification maps to note / idle.
#[test]
fn c46_maps_notification() {
    let event = map_fixture("notification.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::Note);
    assert_eq!(event.activity, Activity::Idle);
    assert_eq!(event.text, "Notification");
}

/// C-46: SubagentStart maps to subagent_started / delegating.
#[test]
fn c46_maps_subagent_start() {
    let event = map_fixture("subagent_start.json");
    assert_eq!(event.kind, EventKind::SubagentStarted);
    assert_eq!(event.activity, Activity::Delegating);
    assert_eq!(event.agent.id, "claude-code:sess_abc:agent_1");
    assert_eq!(event.agent.name, "Explore");
    assert_eq!(event.parent_agent.as_deref(), Some("claude-code:sess_abc"));
}

/// C-46: SubagentStop maps to subagent_finished / idle.
#[test]
fn c46_maps_subagent_stop() {
    let event = map_fixture("subagent_stop.json");
    assert_eq!(event.kind, EventKind::SubagentFinished);
    assert_eq!(event.activity, Activity::Idle);
    assert_eq!(event.text, "SubagentStop");
}

/// C-46: Stop maps to note / idle.
#[test]
fn c46_maps_stop() {
    let event = map_fixture("stop.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::Note);
    assert_eq!(event.activity, Activity::Idle);
    assert_eq!(event.text, "Stop");
}

/// C-46: StopFailure maps to error / failed.
#[test]
fn c46_maps_stop_failure() {
    let event = map_fixture("stop_failure.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::Error);
    assert_eq!(event.activity, Activity::Failed);
    assert_eq!(event.text, "StopFailure");
    assert!(event.tool.is_none());

    let event =
        map_json(r#"{"session_id":"sess_abc","hook_event_name":"StopFailure","tool_name":"Bash"}"#);
    assert!(event.tool.is_none());
}

/// C-46: unknown hooks such as PreCompact map to unknown / idle.
#[test]
fn c46_maps_unknown() {
    let event = map_fixture("unknown_pre_compact.json");
    assert_base(&event);
    assert_eq!(event.kind, EventKind::Unknown);
    assert_eq!(event.activity, Activity::Idle);
    assert_eq!(event.text, "PreCompact");

    for hook in ["PermissionDenied", "PostToolBatch"] {
        let event = map_json(&format!(
            r#"{{"session_id":"sess_abc","hook_event_name":"{hook}"}}"#
        ));
        assert_eq!(event.kind, EventKind::Unknown);
        assert_eq!(event.activity, Activity::Idle);
        assert_eq!(event.text, hook);
    }
}

/// C-46: tool activity table for PreToolUse and PostToolUse.
#[test]
fn c46_tool_activity_table() {
    let cases = [
        ("Edit", Activity::Editing),
        ("MultiEdit", Activity::Editing),
        ("Write", Activity::Editing),
        ("NotebookEdit", Activity::Editing),
        ("Read", Activity::Reading),
        ("Grep", Activity::Reading),
        ("Glob", Activity::Reading),
        ("LS", Activity::Reading),
        ("WebFetch", Activity::Reading),
        ("WebSearch", Activity::Reading),
        ("Task", Activity::Delegating),
        ("Agent", Activity::Delegating),
        ("TodoWrite", Activity::Planning),
        ("Bash", Activity::Running),
        ("mcp__memory__search", Activity::Running),
    ];
    for (tool, activity) in cases {
        for hook in ["PreToolUse", "PostToolUse"] {
            let event = map_json(&format!(
                r#"{{"session_id":"s","hook_event_name":"{hook}","tool_name":"{tool}"}}"#
            ));
            assert_eq!(event.activity, activity, "{hook} {tool}");
            assert_eq!(event.tool.as_deref(), Some(tool));
        }
    }
}

/// C-46: subagent ids, names and parent_agent.
#[test]
fn c46_subagent_ids() {
    let event = map_fixture("subagent_start.json");
    assert_eq!(event.agent.id, "claude-code:sess_abc:agent_1");
    assert_eq!(event.agent.name, "Explore");
    assert_eq!(event.parent_agent.as_deref(), Some("claude-code:sess_abc"));

    let event = map_json(
        r#"{"session_id":"sess_abc","hook_event_name":"PreToolUse","tool_name":"Read","agent_id":"a2"}"#,
    );
    assert_eq!(event.agent.id, "claude-code:sess_abc:a2");
    assert_eq!(event.agent.name, "subagent");
    assert_eq!(event.parent_agent.as_deref(), Some("claude-code:sess_abc"));
}

/// C-46: missing session_id, oversized cwd and control characters.
#[test]
fn c46_missing_and_oversized_fields() {
    let event = map_json(r#"{"hook_event_name":"Stop"}"#);
    assert_eq!(event.agent.id, "claude-code:unknown");

    let event = map_json(r#"{"session_id":"","hook_event_name":"Stop"}"#);
    assert_eq!(event.agent.id, "claude-code:unknown");

    let long_cwd = "x".repeat(300);
    let event = map_json(&format!(
        r#"{{"session_id":"s","cwd":"{long_cwd}","hook_event_name":"Stop"}}"#
    ));
    assert!(event.worktree.is_none());

    let event = map_json(
        "{\"session_id\":\"se\\u0001ss\",\"cwd\":\"C:/tmp/ok\",\"hook_event_name\":\"Stop\",\"tool_name\":\"Ed\\u0007it\"}",
    );
    assert_eq!(event.agent.id, "claude-code:sess");
    assert_eq!(event.worktree.as_deref(), Some("C:/tmp/ok"));
    assert!(!event.text.chars().any(char::is_control));
}

/// C-46: branch is read from the git HEAD file, including worktrees and detached HEAD.
#[test]
fn c46_branch_from_head_file() {
    let root = unique_temp("c46-branch");
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".git/HEAD"), "ref: refs/heads/feature/hooks\n").unwrap();
    let event = map_json(&format!(
        r#"{{"session_id":"s","cwd":{},"hook_event_name":"Stop"}}"#,
        json_path(&root)
    ));
    assert_eq!(event.branch.as_deref(), Some("feature/hooks"));

    let worktree = unique_temp("c46-worktree");
    let gitdir = unique_temp("c46-gitdir");
    fs::create_dir_all(&gitdir).unwrap();
    fs::write(gitdir.join("HEAD"), "ref: refs/heads/linked\n").unwrap();
    fs::create_dir_all(&worktree).unwrap();
    fs::write(
        worktree.join(".git"),
        format!("gitdir: {}\n", gitdir.display()),
    )
    .unwrap();
    let event = map_json(&format!(
        r#"{{"session_id":"s","cwd":{},"hook_event_name":"Stop"}}"#,
        json_path(&worktree)
    ));
    assert_eq!(event.branch.as_deref(), Some("linked"));

    fs::write(
        root.join(".git/HEAD"),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
    )
    .unwrap();
    let event = map_json(&format!(
        r#"{{"session_id":"s","cwd":{},"hook_event_name":"Stop"}}"#,
        json_path(&root)
    ));
    assert!(event.branch.is_none());
}

/// C-46: `task` comes from `COLMENA_TASK` when the value is a valid task id.
#[test]
fn c46_task_from_env() {
    let time = Timestamp::parse("2026-12-22T12:00:00.000Z").unwrap();
    let input = br#"{"session_id":"sess_abc","hook_event_name":"Stop"}"#;

    let with_task = map_hook(
        input,
        &HookEnv {
            task: Some("005-T2a".into()),
            time: time.clone(),
        },
    );
    assert_eq!(with_task.task.as_ref().map(|t| t.as_str()), Some("005-T2a"));

    let without = map_hook(
        input,
        &HookEnv {
            task: None,
            time: time.clone(),
        },
    );
    assert!(without.task.is_none());

    let bad = map_hook(
        input,
        &HookEnv {
            task: Some("bad\u{7}id".into()),
            time,
        },
    );
    assert!(bad.task.is_none());
    let json = serde_json::to_string(&bad).unwrap();
    parse_event(&json).unwrap();

    let _guard = ENV_LOCK.lock().unwrap();
    let previous = std::env::var("COLMENA_TASK").ok();
    std::env::set_var("COLMENA_TASK", "from-process");
    let env = HookEnv::from_process();
    assert_eq!(env.task.as_deref(), Some("from-process"));
    let event = map_hook(input, &env);
    let encoded = serde_json::to_string(&event).unwrap();
    parse_event(&encoded).unwrap();
    assert_eq!(
        event.task.as_ref().map(|t| t.as_str()),
        Some("from-process")
    );

    std::env::remove_var("COLMENA_TASK");
    let env = HookEnv::from_process();
    assert!(env.task.is_none());
    let event = map_hook(input, &env);
    let encoded = serde_json::to_string(&event).unwrap();
    parse_event(&encoded).unwrap();
    assert!(event.task.is_none());

    match previous {
        Some(value) => std::env::set_var("COLMENA_TASK", value),
        None => std::env::remove_var("COLMENA_TASK"),
    }
}

fn unique_temp(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("colmena-{label}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn json_path(path: &std::path::Path) -> String {
    serde_json::to_string(&path.to_string_lossy()).unwrap()
}

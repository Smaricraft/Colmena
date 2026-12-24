//! Wire format of `Event` and `Message` (C-14, C-15).

mod common;

use colmena_contracts::*;
use common::*;
use serde_json::json;

/// C-14: a full and a minimal event serialize, then deserialize, unchanged.
#[test]
fn c14_event_round_trip() {
    for event in [full_event(), minimal_event()] {
        let text = serde_json::to_string(&event).unwrap();
        assert_eq!(parse_event(&text).unwrap(), event, "{text}");
    }
}

/// C-14: field names and enum values are `snake_case`, `None` fields are
/// omitted, and `criteria` defaults to empty.
#[test]
fn c14_event_wire_shape() {
    let minimal = serde_json::to_value(minimal_event()).unwrap();
    assert_eq!(
        minimal,
        json!({
            "v": 1,
            "id": EVENT_ID,
            "time": TIME,
            "agent": { "id": "claude-1", "kind": "claude_code", "name": "Claude" },
            "source": "hook",
            "kind": "note",
            "activity": "idle",
            "text": "",
            "criteria": []
        })
    );

    let mut without_criteria = minimal.clone();
    without_criteria.as_object_mut().unwrap().remove("criteria");
    let back = parse_event(&without_criteria.to_string()).unwrap();
    assert!(back.criteria.is_empty());

    let full = serde_json::to_value(full_event()).unwrap();
    assert_eq!(full["parent_agent"], "claude-0");
    assert_eq!(full["kind"], "tool_started");
    assert_eq!(full["message"], MESSAGE_ID);
    assert_eq!(full["criteria"], json!(["C-14", "C-1234"]));

    let mut waiting = minimal_event();
    waiting.activity = Activity::WaitingPermission;
    waiting.agent.kind = AgentKind::GrokBuild;
    waiting.kind = EventKind::PermissionRequested;
    let v = serde_json::to_value(waiting).unwrap();
    assert_eq!(v["activity"], "waiting_permission");
    assert_eq!(v["agent"]["kind"], "grok_build");
    assert_eq!(v["kind"], "permission_requested");
}

/// C-14: unknown `kind`, `source` and `agent.kind` values fall back to
/// `unknown`, `unknown` and `other`; an unknown `activity` is rejected.
#[test]
fn c14_unknown_enum_values_fall_back() {
    let mut doc = serde_json::to_value(minimal_event()).unwrap();
    doc["kind"] = json!("context_compacted");
    doc["source"] = json!("websocket");
    doc["agent"]["kind"] = json!("future_agent");
    let event = parse_event(&doc.to_string()).unwrap();
    assert_eq!(event.kind, EventKind::Unknown);
    assert_eq!(event.source, EventSource::Unknown);
    assert_eq!(event.agent.kind, AgentKind::Other);

    doc["activity"] = json!("dancing");
    assert!(matches!(
        parse_event(&doc.to_string()),
        Err(ContractError::Malformed(_))
    ));

    let mut msg = serde_json::to_value(message(MessageKind::Order)).unwrap();
    msg["kind"] = json!("gossip");
    assert!(matches!(
        parse_message(&msg.to_string()),
        Err(ContractError::Malformed(_))
    ));
}

/// C-15: a message of each kind serializes, then deserializes, unchanged,
/// and so does one with no optional field.
#[test]
fn c15_message_round_trip() {
    for kind in MessageKind::ALL {
        let msg = message(kind);
        let text = serde_json::to_string(&msg).unwrap();
        assert_eq!(parse_message(&text).unwrap(), msg, "{text}");
    }

    let minimal = Message {
        task: None,
        branch: None,
        criteria: Vec::new(),
        reply_to: None,
        ..message(MessageKind::Notice)
    };
    let value = serde_json::to_value(&minimal).unwrap();
    for absent in ["task", "branch", "reply_to"] {
        assert!(value.get(absent).is_none(), "{absent} must be omitted");
    }
    assert_eq!(value["kind"], "notice");
    assert_eq!(parse_message(&value.to_string()).unwrap(), minimal);
}

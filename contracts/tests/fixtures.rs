//! Example documents in `contracts/fixtures/` (C-21).

mod common;

use std::collections::BTreeSet;

use colmena_contracts::*;

/// C-21: every valid fixture parses and re-serializes to the same JSON, and
/// there is one event per `Activity` and one message per `MessageKind`.
#[test]
fn c21_valid_fixtures_parse() {
    let mut activities = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    for (name, text) in common::fixtures("valid") {
        let original: serde_json::Value = serde_json::from_str(&text).unwrap();
        let again = if let Some(rest) = name.strip_prefix("event_") {
            let event = parse_event(&text).unwrap_or_else(|e| panic!("valid/{name}: {e}"));
            let value = serde_json::to_value(&event).unwrap();
            assert_eq!(value["activity"], rest.trim_end_matches(".json"), "{name}");
            activities.insert(format!("{:?}", event.activity));
            value
        } else if name.starts_with("message_") {
            let message = parse_message(&text).unwrap_or_else(|e| panic!("valid/{name}: {e}"));
            kinds.insert(format!("{:?}", message.kind));
            serde_json::to_value(&message).unwrap()
        } else {
            panic!("fixture {name} must start with event_ or message_");
        };
        let mut original = original;
        // `criteria` is always written, even when the fixture leaves it out.
        if original.get("criteria").is_none() {
            original["criteria"] = serde_json::json!([]);
        }
        assert_eq!(again, original, "valid/{name} does not round-trip");
    }
    for activity in Activity::ALL {
        assert!(
            activities.contains(&format!("{activity:?}")),
            "no valid event fixture for {activity:?}"
        );
    }
    for kind in MessageKind::ALL {
        assert!(
            kinds.contains(&format!("{kind:?}")),
            "no valid message fixture for {kind:?}"
        );
    }
}

/// C-21: every invalid fixture fails, with the error its name gives:
/// `<event|message>_<error code>[__detail].json`. There are at least three.
#[test]
fn c21_invalid_fixtures_fail() {
    let invalid = common::fixtures("invalid");
    assert!(invalid.len() >= 3, "need at least three invalid fixtures");
    for (name, text) in invalid {
        let stem = name.trim_end_matches(".json");
        let rule = stem.split("__").next().unwrap();
        let err = if let Some(code) = rule.strip_prefix("event_") {
            (code, parse_event(&text).err())
        } else if let Some(code) = rule.strip_prefix("message_") {
            (code, parse_message(&text).err())
        } else {
            panic!("fixture {name} must start with event_ or message_");
        };
        match err {
            (code, Some(e)) => assert_eq!(e.code(), code, "invalid/{name}: {e}"),
            (_, None) => panic!("invalid/{name} parses"),
        }
    }
}

//! Validated parsing (C-16) and versioning (C-17).

mod common;

use colmena_contracts::limits::*;
use colmena_contracts::*;
use common::*;
use serde_json::{json, Value};

fn event_with(f: impl FnOnce(&mut Value)) -> Result<Event, ContractError> {
    let mut doc = event_json();
    f(&mut doc);
    parse_event(&doc.to_string())
}

fn message_with(f: impl FnOnce(&mut Value)) -> Result<Message, ContractError> {
    let mut doc = message_json();
    f(&mut doc);
    parse_message(&doc.to_string())
}

#[track_caller]
fn assert_invalid<T: std::fmt::Debug>(result: Result<T, ContractError>, field: &str, rule: Rule) {
    match result {
        Err(ContractError::Invalid { field: f, rule: r }) => {
            assert_eq!((f.as_str(), r), (field, rule));
        }
        other => panic!("expected `{field}` {rule:?}, got {other:?}"),
    }
}

/// C-16: input larger than 64 KiB is rejected before any parsing, even when
/// it is not JSON; exactly 64 KiB is still parsed.
#[test]
fn c16_rejects_input_over_64_kib() {
    let big = "x".repeat(MAX_DOCUMENT_BYTES + 1);
    assert_eq!(
        parse_event(&big),
        Err(ContractError::TooLarge {
            len: MAX_DOCUMENT_BYTES + 1,
            max: MAX_DOCUMENT_BYTES
        })
    );
    assert!(matches!(
        parse_message(&big),
        Err(ContractError::TooLarge { .. })
    ));

    // A valid event padded with whitespace to exactly the limit.
    let mut at_limit = event_json().to_string();
    at_limit.push_str(&" ".repeat(MAX_DOCUMENT_BYTES - at_limit.len()));
    assert_eq!(at_limit.len(), MAX_DOCUMENT_BYTES);
    assert!(parse_event(&at_limit).is_ok());
}

/// C-16: `text` is at most 500 characters in an event and 4000 in a message,
/// counted as Unicode scalar values.
#[test]
fn c16_rejects_long_text() {
    let ok = "é".repeat(MAX_EVENT_TEXT);
    assert!(event_with(|d| d["text"] = json!(ok)).is_ok());
    assert_invalid(
        event_with(|d| d["text"] = json!("é".repeat(MAX_EVENT_TEXT + 1))),
        "text",
        Rule::TooLong { max: 500 },
    );

    assert!(message_with(|d| d["text"] = json!("x".repeat(MAX_MESSAGE_TEXT))).is_ok());
    assert_invalid(
        message_with(|d| d["text"] = json!("x".repeat(MAX_MESSAGE_TEXT + 1))),
        "text",
        Rule::TooLong { max: 4000 },
    );
}

/// C-16: `text` has no control characters other than `\n` and `\t`.
#[test]
fn c16_rejects_control_characters_in_text() {
    assert!(event_with(|d| d["text"] = json!("a\nb\tc")).is_ok());
    for bad in ["\u{1b}[31m", "a\rb", "\0", "\u{7f}", "\u{85}", "\u{9b}2J"] {
        assert_invalid(
            event_with(|d| d["text"] = json!(bad)),
            "text",
            Rule::ControlCharacter,
        );
        assert_invalid(
            message_with(|d| d["text"] = json!(bad)),
            "text",
            Rule::ControlCharacter,
        );
    }
}

/// C-16: at most 50 criteria.
#[test]
fn c16_rejects_more_than_50_criteria() {
    let ids = |n: usize| -> Vec<String> { (0..n).map(|i| format!("C-{:02}", i + 10)).collect() };
    assert!(event_with(|d| d["criteria"] = json!(ids(MAX_CRITERIA))).is_ok());
    assert_invalid(
        event_with(|d| d["criteria"] = json!(ids(MAX_CRITERIA + 1))),
        "criteria",
        Rule::TooManyItems { max: 50 },
    );
    assert_invalid(
        message_with(|d| d["criteria"] = json!(ids(MAX_CRITERIA + 1))),
        "criteria",
        Rule::TooManyItems { max: 50 },
    );
}

/// C-16: a criterion id is `C-` and 2 to 4 ASCII digits (`[0-9]`, not `\d`).
#[test]
fn c16_rejects_bad_criterion_ids() {
    for ok in ["C-01", "C-123", "C-9999"] {
        assert!(CriterionId::parse(ok).is_ok(), "{ok}");
    }
    for bad in [
        "C-1", "C-12345", "c-14", "C14", "C-1a", "C-", "", " C-14", "C-14 ", "C-١٢", "C-１２",
    ] {
        assert_invalid(
            event_with(|d| d["criteria"] = json!(["C-14", bad])),
            "criteria[1]",
            Rule::BadCriterionId,
        );
    }
    assert_invalid(
        message_with(|d| d["criteria"] = json!(["C-1"])),
        "criteria[0]",
        Rule::BadCriterionId,
    );
}

/// C-16: an agent id, `from` or `to` is 1 to 200 characters. Beyond the
/// spec, they and `agent.name`, `parent_agent` and `task` also refuse control
/// characters.
#[test]
fn c16_rejects_bad_agent_ids() {
    let long = "a".repeat(MAX_AGENT_ID + 1);
    let max = Rule::TooLong { max: 200 };
    assert!(event_with(|d| d["agent"]["id"] = json!("a".repeat(MAX_AGENT_ID))).is_ok());

    assert_invalid(
        event_with(|d| d["agent"]["id"] = json!("")),
        "agent.id",
        Rule::Empty,
    );
    assert_invalid(
        event_with(|d| d["agent"]["id"] = json!(long)),
        "agent.id",
        max,
    );
    assert_invalid(
        event_with(|d| d["agent"]["id"] = json!("a\u{1b}")),
        "agent.id",
        Rule::ControlCharacter,
    );
    assert_invalid(
        event_with(|d| d["agent"]["name"] = json!("")),
        "agent.name",
        Rule::Empty,
    );
    assert_invalid(
        event_with(|d| d["parent_agent"] = json!(long)),
        "parent_agent",
        max,
    );
    assert_invalid(event_with(|d| d["task"] = json!("")), "task", Rule::Empty);
    for field in ["from", "to"] {
        assert_invalid(message_with(|d| d[field] = json!("")), field, Rule::Empty);
        assert_invalid(message_with(|d| d[field] = json!(long)), field, max);
        assert_invalid(
            message_with(|d| d[field] = json!("x\n")),
            field,
            Rule::ControlCharacter,
        );
    }
}

/// C-16: `branch`, `worktree` and `tool` have no control characters and are
/// at most 255 characters.
#[test]
fn c16_rejects_bad_branch_worktree_and_tool() {
    let long = "b".repeat(MAX_LABEL + 1);
    for field in ["branch", "worktree", "tool"] {
        assert!(event_with(|d| d[field] = json!("b".repeat(MAX_LABEL))).is_ok());
        assert_invalid(
            event_with(|d| d[field] = json!(long)),
            field,
            Rule::TooLong { max: 255 },
        );
        // Not even newline or tab, unlike `text`.
        for bad in ["main\n", "a\tb", "\u{1b}]0;x\u{7}"] {
            assert_invalid(
                event_with(|d| d[field] = json!(bad)),
                field,
                Rule::ControlCharacter,
            );
        }
    }
    assert_invalid(
        message_with(|d| d["branch"] = json!("main\r")),
        "branch",
        Rule::ControlCharacter,
    );
}

/// C-16: every id is a lowercase, hyphenated UUID with version 7.
#[test]
fn c16_rejects_ids_that_are_not_uuid_v7() {
    for bad in [
        "0f8fad5b-d9cb-469f-a165-70867728950e",   // v4
        "019b4a3e-8c00-1a10-8001-000000000001",   // v1
        "019b4a3e-8c00-7a10-c001-000000000001",   // wrong variant
        "019B4A3E-8C00-7A10-8001-000000000001",   // uppercase
        "019b4a3e8c007a108001000000000001",       // no hyphens
        "{019b4a3e-8c00-7a10-8001-000000000001}", // braced
        "urn:uuid:019b4a3e-8c00-7a10-8001-000000000001",
        "",
        "not-a-uuid",
    ] {
        assert_invalid(event_with(|d| d["id"] = json!(bad)), "id", Rule::NotUuidV7);
        assert_invalid(
            event_with(|d| d["message"] = json!(bad)),
            "message",
            Rule::NotUuidV7,
        );
        assert_invalid(
            message_with(|d| d["id"] = json!(bad)),
            "id",
            Rule::NotUuidV7,
        );
        assert_invalid(
            message_with(|d| d["reply_to"] = json!(bad)),
            "reply_to",
            Rule::NotUuidV7,
        );
    }
}

/// C-16: `time` is exactly `YYYY-MM-DDTHH:MM:SS.mmmZ` and a real date and time.
#[test]
fn c16_rejects_bad_timestamps() {
    for ok in [
        "2026-12-21T10:00:00.000Z",
        "2024-02-29T23:59:59.999Z",
        "2000-02-29T00:00:00.000Z",
    ] {
        assert!(event_with(|d| d["time"] = json!(ok)).is_ok(), "{ok}");
    }
    for bad in [
        "2026-13-01T10:00:00.000Z",  // month 13
        "2026-00-01T10:00:00.000Z",  // month 0
        "2026-12-21T25:00:00.000Z",  // hour 25
        "2026-12-21T10:60:00.000Z",  // minute 60
        "2026-12-21T10:00:60.000Z",  // leap second
        "2026-02-29T10:00:00.000Z",  // not a leap year
        "1900-02-29T10:00:00.000Z",  // not a leap year
        "2026-04-31T10:00:00.000Z",  // April has 30 days
        "2026-12-00T10:00:00.000Z",  // day 0
        "2026-12-21T10:00:00Z",      // no milliseconds
        "2026-12-21T10:00:00.00Z",   // two digits
        "2026-12-21T10:00:00.0000Z", // four digits
        "2026-12-21T10:00:00.000+00:00",
        "2026-12-21T10:00:00.000z",
        "2026-12-21 10:00:00.000Z",
        "2026-12-21T10:00:00.000",
        "+2026-12-21T10:00:00.000Z",
        "２０２６-12-21T10:00:00.000Z",
        "",
    ] {
        assert_invalid(
            event_with(|d| d["time"] = json!(bad)),
            "time",
            Rule::BadTimestamp,
        );
        assert_invalid(
            message_with(|d| d["time"] = json!(bad)),
            "time",
            Rule::BadTimestamp,
        );
    }
}

/// C-17: `SCHEMA_VERSION` is 1, and any other `v` is a version error, even
/// when the rest of the document is not a valid v1 document.
#[test]
fn c17_rejects_other_major() {
    assert_eq!(SCHEMA_VERSION, 1);
    let version = |found: Option<&str>| ContractError::Version {
        found: found.map(str::to_owned),
        expected: 1,
    };

    assert_eq!(
        parse_event(r#"{"v": 2, "id": 7, "kind": ["not", "v1"]}"#),
        Err(version(Some("2")))
    );
    assert_eq!(parse_message(r#"{"v": 0}"#), Err(version(Some("0"))));
    assert_eq!(parse_event(r#"{"v": "1"}"#), Err(version(Some("\"1\""))));
    assert_eq!(parse_event(r#"{"v": 1.0}"#), Err(version(Some("1.0"))));
    assert_eq!(parse_event(r#"{"v": -1}"#), Err(version(Some("-1"))));
    assert_eq!(parse_event(r#"{"v": null}"#), Err(version(None)));
    assert_eq!(parse_event(r#"{"text": "no v"}"#), Err(version(None)));

    let mut doc = event_json();
    doc["v"] = json!(4_294_967_297u64);
    assert_eq!(
        parse_event(&doc.to_string()),
        Err(version(Some("4294967297")))
    );
    // Control characters in an echoed `v` are escaped.
    match parse_event(r#"{"v": "\u001b[2J"}"#) {
        Err(ContractError::Version { found: Some(v), .. }) => {
            assert!(!v.chars().any(char::is_control), "{v:?}")
        }
        other => panic!("{other:?}"),
    }
}

/// C-17: unknown extra fields are accepted and ignored (decision 0003).
#[test]
fn c17_ignores_unknown_fields() {
    let mut doc = event_json();
    doc["added_in_v1_1"] = json!({ "nested": [1, 2, 3] });
    doc["agent"]["color"] = json!("blue");
    assert_eq!(parse_event(&doc.to_string()).unwrap(), full_event());

    let mut msg = message_json();
    msg["priority"] = json!("high");
    assert_eq!(
        parse_message(&msg.to_string()).unwrap(),
        message(MessageKind::Order)
    );
}

/// C-17: deeply nested, truncated or otherwise malformed JSON returns an
/// error and never panics.
#[test]
fn c17_malformed_input_no_panic() {
    let deep_array = format!("{}{}", "[".repeat(20_000), "]".repeat(20_000));
    let deep_object = format!("{}1{}", r#"{"a":"#.repeat(10_000), "}".repeat(10_000));
    let deep_inside_v1 = format!(r#"{{"v":1,"x":{}}}"#, "[".repeat(5_000));
    let full = event_json().to_string();
    let mut inputs = vec![
        String::new(),
        " ".into(),
        "null".into(),
        "[]".into(),
        "1".into(),
        "\"v\"".into(),
        "{".into(),
        r#"{"v":1"#.into(),
        r#"{"v":1,}"#.into(),
        "\u{feff}{\"v\":1}".into(),
        r#"{"v":1,"v":1}"#.into(),
        deep_array,
        deep_object,
        deep_inside_v1,
    ];
    // Every prefix of a valid event.
    let mut cut = 0;
    while cut < full.len() {
        inputs.push(full[..cut].to_owned());
        cut += 7;
    }
    for input in &inputs {
        let event = std::panic::catch_unwind(|| parse_event(input));
        let message = std::panic::catch_unwind(|| parse_message(input));
        let shown: String = input.chars().take(40).collect();
        assert!(event.expect("parse_event panicked").is_err(), "{shown}");
        assert!(message.expect("parse_message panicked").is_err(), "{shown}");
    }

    // A malformed v1 document with a terminal escape in it: the error text is safe.
    let mut doc = event_json();
    doc["activity"] = json!("\u{1b}[2J");
    match parse_event(&doc.to_string()) {
        Err(e @ ContractError::Malformed(_)) => {
            assert!(!e.to_string().chars().any(char::is_control), "{e}")
        }
        other => panic!("{other:?}"),
    }
}

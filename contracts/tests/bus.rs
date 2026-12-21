//! `BusItem`, `BusFrame` and `validate_*` (spec 003, C-23).

mod common;

use colmena_contracts::ts_export::schema_dir;
use colmena_contracts::*;
use common::{full_event, message, minimal_event};
use serde_json::{json, Value};

fn frames() -> Vec<BusFrame> {
    vec![
        BusFrame::Item(BusItem::Event(minimal_event())),
        BusFrame::Item(BusItem::Event(full_event())),
        BusFrame::Item(BusItem::Message(message(MessageKind::Delivery))),
        BusFrame::Lagged { missed: 0 },
        BusFrame::Lagged { missed: 12_345 },
        BusFrame::SnapshotEnd,
    ]
}

fn validator(name: &str) -> jsonschema::Validator {
    let text = std::fs::read_to_string(schema_dir().join(name)).unwrap();
    let schema: Value = serde_json::from_str(&text).unwrap();
    jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{name} is not a schema: {e}"))
}

/// C-23: every kind of frame survives a JSON round trip, has the adjacently
/// tagged shape the generated TypeScript describes, and matches
/// `bus_frame.schema.json`.
#[test]
fn c23_bus_frame_round_trip() {
    let schema = validator("bus_frame.schema.json");
    for frame in frames() {
        let text = serde_json::to_string(&frame).unwrap();
        let back: BusFrame = serde_json::from_str(&text).unwrap();
        assert_eq!(back, frame, "round trip of {text}");

        let value: Value = serde_json::from_str(&text).unwrap();
        let errors: Vec<_> = schema.iter_errors(&value).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{text} fails its schema: {errors:?}");
    }

    // The exact wire shape.
    let lagged = serde_json::to_value(BusFrame::Lagged { missed: 3 }).unwrap();
    assert_eq!(lagged, json!({ "type": "lagged", "data": { "missed": 3 } }));
    let end = serde_json::to_value(BusFrame::SnapshotEnd).unwrap();
    assert_eq!(end, json!({ "type": "snapshot_end" }));
    let item = serde_json::to_value(BusFrame::Item(BusItem::Event(full_event()))).unwrap();
    assert_eq!(item["type"], "item");
    assert_eq!(item["data"]["type"], "event");
    assert_eq!(
        item["data"]["data"],
        serde_json::to_value(full_event()).unwrap()
    );
    let item = serde_json::to_value(BusItem::Message(message(MessageKind::Order))).unwrap();
    assert_eq!(item["type"], "message");
    assert_eq!(item["data"]["kind"], "order");

    // `bus_item.schema.json` accepts both kinds of item and refuses an
    // unknown tag.
    let item_schema = validator("bus_item.schema.json");
    for item in [
        BusItem::Event(full_event()),
        BusItem::Message(message(MessageKind::Notice)),
    ] {
        assert!(item_schema.is_valid(&serde_json::to_value(&item).unwrap()));
    }
    assert!(!item_schema.is_valid(&json!({ "type": "other", "data": {} })));
}

/// C-23: `validate_event` and `validate_message` give exactly the result of
/// `parse_event` and `parse_message` for every fixture that deserializes,
/// and `BusItem::validate` uses them.
#[test]
fn c23_validate_matches_parse() {
    let mut compared = 0;
    for kind in ["valid", "invalid"] {
        for (name, text) in common::fixtures(kind) {
            let (parsed, built) = if name.starts_with("event_") {
                let parsed = parse_event(&text).map(|_| ());
                let built = serde_json::from_str::<Event>(&text).ok().map(|e| {
                    let direct = validate_event(&e);
                    assert_eq!(BusItem::Event(e).validate(), direct, "{kind}/{name}");
                    direct
                });
                (parsed, built)
            } else {
                let parsed = parse_message(&text).map(|_| ());
                let built = serde_json::from_str::<Message>(&text).ok().map(|m| {
                    let direct = validate_message(&m);
                    assert_eq!(BusItem::Message(m).validate(), direct, "{kind}/{name}");
                    direct
                });
                (parsed, built)
            };
            match built {
                Some(built) => {
                    assert_eq!(built, parsed, "{kind}/{name}");
                    compared += 1;
                }
                // Only parse errors that no built value can have.
                None => assert!(
                    matches!(
                        parsed,
                        Err(ContractError::Malformed(_)
                            | ContractError::Version { .. }
                            | ContractError::TooLarge { .. })
                    ),
                    "{kind}/{name}: {parsed:?}"
                ),
            }
        }
    }
    assert!(compared >= 20, "only {compared} fixtures were compared");

    // Built values break the same rules, with the same field paths.
    let mut e = full_event();
    e.agent.id = String::new();
    assert_eq!(
        validate_event(&e),
        parse_event(&serde_json::to_string(&e).unwrap()).map(|_| ())
    );
    assert!(matches!(
        validate_event(&e),
        Err(ContractError::Invalid { ref field, rule: Rule::Empty }) if field == "agent.id"
    ));

    let mut e = full_event();
    e.v = 2;
    assert!(matches!(
        validate_event(&e),
        Err(ContractError::Version { found: Some(ref v), expected: 1 }) if v == "2"
    ));
    assert_eq!(
        validate_event(&e),
        parse_event(&serde_json::to_string(&e).unwrap()).map(|_| ())
    );

    let mut m = message(MessageKind::Question);
    m.text = "bell\u{7}".into();
    assert!(matches!(
        validate_message(&m),
        Err(ContractError::Invalid { ref field, rule: Rule::ControlCharacter }) if field == "text"
    ));
    assert_eq!(
        validate_message(&m),
        parse_message(&serde_json::to_string(&m).unwrap()).map(|_| ())
    );
    assert_eq!(BusItem::Message(m.clone()).validate(), validate_message(&m));

    assert_eq!(validate_event(&full_event()), Ok(()));
    assert_eq!(validate_message(&message(MessageKind::Order)), Ok(()));
}

//! JSON Schema drift check and fixture validation (decision 0002, C-19).

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use colmena_contracts::ts_export::{render_schema, schema_dir, SCHEMA_DIR};
use serde_json::Value;

const REGENERATE: &str = "cargo run -p colmena-contracts --example export_ts";

/// Invalid fixtures whose broken rule JSON Schema cannot express: a day that
/// does not exist in its month.
const SCHEMA_CANNOT_TELL: &[&str] = &["event_bad_timestamp__feb_30.json"];

/// C-19: the committed `contracts/schema/` files match what `schemars`
/// renders, byte for byte, and there are no orphan files.
#[test]
fn c19_generated_schema_is_up_to_date() {
    let dir = schema_dir();
    let files = render_schema().expect("schemars failed to render the schema");

    let mut stale = Vec::new();
    for file in &files {
        let path = dir.join(&file.relative_path);
        match std::fs::read_to_string(&path) {
            Ok(committed) if committed == file.contents => {}
            Ok(_) => stale.push(format!("{} differs", path.display())),
            Err(err) => stale.push(format!("{} cannot be read: {err}", path.display())),
        }
    }
    assert!(
        stale.is_empty(),
        "contracts/{SCHEMA_DIR} is out of date:\n  {}\nRegenerate it with `{REGENERATE}` and commit the result.",
        stale.join("\n  ")
    );

    let rendered: BTreeSet<PathBuf> = files.into_iter().map(|f| f.relative_path).collect();
    let orphans: Vec<_> = common::files_under(&dir)
        .into_iter()
        .filter(|p| !rendered.contains(p))
        .map(|p| p.display().to_string())
        .collect();
    assert!(
        orphans.is_empty(),
        "contracts/{SCHEMA_DIR} has files no Rust type produces: {orphans:?}"
    );
}

fn validator(name: &str) -> jsonschema::Validator {
    let text = std::fs::read_to_string(schema_dir().join(name)).unwrap();
    let schema: Value = serde_json::from_str(&text).unwrap();
    jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{name} is not a schema: {e}"))
}

/// C-19: every valid fixture matches its schema, and every invalid one fails
/// it, except the few rules JSON Schema cannot express.
#[test]
fn c19_fixtures_match_schema() {
    let event = validator("event.schema.json");
    let message = validator("message.schema.json");
    let pick = |name: &str| {
        if name.starts_with("event_") {
            &event
        } else if name.starts_with("message_") {
            &message
        } else {
            panic!("fixture {name} must start with event_ or message_")
        }
    };

    let valid = common::fixtures("valid");
    assert!(!valid.is_empty());
    for (name, text) in &valid {
        let doc: Value = serde_json::from_str(text).unwrap();
        let errors: Vec<_> = pick(name)
            .iter_errors(&doc)
            .map(|e| e.to_string())
            .collect();
        assert!(
            errors.is_empty(),
            "valid/{name} fails its schema: {errors:?}"
        );
    }

    for (name, text) in common::fixtures("invalid") {
        let doc: Value = serde_json::from_str(&text).unwrap();
        let passes = pick(&name).is_valid(&doc);
        if SCHEMA_CANNOT_TELL.contains(&name.as_str()) {
            assert!(passes, "invalid/{name} was expected to pass the schema");
        } else {
            assert!(!passes, "invalid/{name} passes its schema");
        }
    }
}

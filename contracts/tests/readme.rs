//! `contracts/README.md` documents the wire format (C-22).

mod common;

use colmena_contracts::limits::*;
use colmena_contracts::ts_export::render_schema;

/// C-22: the README names every field of `Event` and `Message` (read from the
/// generated schema, so a new field cannot be forgotten), every activity, the
/// limits, the versioning rule and the regenerate command, and keeps its
/// original text.
#[test]
fn c22_readme_documents_the_format() {
    let readme = std::fs::read_to_string(common::crate_dir().join("README.md")).unwrap();

    // Only the two documents have a field table; the bus wrappers are
    // described in prose.
    for file in render_schema().unwrap().into_iter().filter(|f| {
        f.relative_path.as_os_str() == "event.schema.json"
            || f.relative_path.as_os_str() == "message.schema.json"
    }) {
        let schema: serde_json::Value = serde_json::from_str(&file.contents).unwrap();
        let mut fields: Vec<String> = schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        if let Some(agent) = schema["$defs"]["AgentRef"]["properties"].as_object() {
            fields.extend(agent.keys().map(|k| format!("agent.{k}")));
        }
        for field in fields {
            assert!(
                readme.contains(&format!("| `{field}` |")),
                "README.md has no table row for `{field}` ({})",
                file.relative_path.display()
            );
        }
    }

    for activity in [
        "editing",
        "running",
        "reading",
        "planning",
        "delegating",
        "waiting_permission",
        "failed",
        "idle",
    ] {
        assert!(
            readme.contains(&format!("| `{activity}` |")),
            "README.md has no posture row for `{activity}`"
        );
    }

    for needle in [
        "64 KiB".to_owned(),
        MAX_EVENT_TEXT.to_string(),
        MAX_MESSAGE_TEXT.to_string(),
        MAX_CRITERIA.to_string(),
        MAX_AGENT_ID.to_string(),
        MAX_LABEL.to_string(),
        "## Versioning".to_owned(),
        "### Bus items and frames".to_owned(),
        "cargo run -p colmena-contracts --example export_ts".to_owned(),
        // Original text from spec 001.
        "Only Claude changes them. Every change needs a decision record in `docs/decisions/`."
            .to_owned(),
    ] {
        assert!(
            readme.contains(&needle),
            "README.md does not mention {needle:?}"
        );
    }
}

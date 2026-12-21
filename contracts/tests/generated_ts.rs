//! Drift checks for the generated TypeScript (decision 0002, C-04 and C-18).

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use colmena_contracts::ts_export::{generated_ts_dir, render, GENERATED_TS_DIR};

const REGENERATE: &str = "cargo run -p colmena-contracts --example export_ts";

/// C-04, C-18: the committed `contracts/generated/ts/*.ts` files match what
/// `ts-rs` renders from the current Rust types, byte for byte, for every
/// exported type (`AppInfo`, `Event`, `Message`, `BusFrame` and their nested
/// types). C-23: `BusItem` and `BusFrame` are among them.
#[test]
fn c04_generated_ts_is_up_to_date() {
    let dir = generated_ts_dir();
    let files = render().expect("ts-rs failed to render the contract types");

    let names: BTreeSet<_> = files
        .iter()
        .map(|f| f.relative_path.to_string_lossy().into_owned())
        .collect();
    for expected in [
        "AppInfo.ts",
        "Event.ts",
        "AgentRef.ts",
        "AgentKind.ts",
        "EventSource.ts",
        "EventKind.ts",
        "Activity.ts",
        "Message.ts",
        "MessageKind.ts",
        "EventId.ts",
        "MessageId.ts",
        "TaskId.ts",
        "CriterionId.ts",
        "Timestamp.ts",
        "BusItem.ts",
        "BusFrame.ts",
    ] {
        assert!(
            names.contains(expected),
            "render() does not produce {expected}"
        );
    }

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
        "contracts/{GENERATED_TS_DIR} is out of date:\n  {}\nRegenerate it with `{REGENERATE}` and commit the result.",
        stale.join("\n  ")
    );
}

/// C-18: every `.ts` file in `contracts/generated/ts/` is produced by `render()`.
#[test]
fn c18_no_orphan_ts_files() {
    let rendered: BTreeSet<PathBuf> = render()
        .expect("ts-rs failed to render the contract types")
        .into_iter()
        .map(|f| f.relative_path)
        .collect();
    let orphans: Vec<_> = common::files_under(&generated_ts_dir())
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "ts"))
        .filter(|p| !rendered.contains(p))
        .map(|p| p.display().to_string())
        .collect();
    assert!(
        orphans.is_empty(),
        "contracts/{GENERATED_TS_DIR} has files no Rust type produces: {orphans:?}. Delete them, or export the type."
    );
}

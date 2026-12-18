//! Drift check for the generated TypeScript (decision 0002).

use colmena_contracts::ts_export::{generated_ts_dir, render, GENERATED_TS_DIR};

const REGENERATE: &str = "cargo run -p colmena-contracts --example export_ts";

/// C-04: the committed `contracts/generated/ts/*.ts` files match what `ts-rs`
/// renders from the current Rust types, byte for byte.
#[test]
fn c04_generated_ts_is_up_to_date() {
    let dir = generated_ts_dir();
    let files = render().expect("ts-rs failed to render the contract types");
    assert!(!files.is_empty(), "no contract types are exported");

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

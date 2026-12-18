//! Regenerates `contracts/generated/ts/` from the Rust contract types.
//!
//! Run with: `cargo run -p colmena-contracts --example export_ts`

use std::error::Error;

use colmena_contracts::ts_export::{generated_ts_dir, render};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = generated_ts_dir();
    for file in render()? {
        let path = dir.join(&file.relative_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, file.contents.as_bytes())?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

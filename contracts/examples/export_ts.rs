//! Regenerates `contracts/generated/ts/` and `contracts/schema/` from the Rust
//! contract types.
//!
//! Run with: `cargo run -p colmena-contracts --example export_ts`

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    for path in colmena_contracts::ts_export::export_all()? {
        println!("wrote {}", path.display());
    }
    Ok(())
}

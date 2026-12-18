# Contracts

Event formats, inter-agent messages and types shared between the Rust core and the UI.
Only Claude changes them. Every change needs a decision record in `docs/decisions/`.

The Rust types in this crate are the source of truth. TypeScript (`generated/ts/`) and JSON Schema (`schema/`) are generated from them and never edited by hand. See `docs/decisions/0002-contracts-generated-from-rust.md`.

## Regenerating the TypeScript

After changing a type, regenerate `generated/ts/` from the repository root and commit the result:

```
cargo run -p colmena-contracts --example export_ts
```

The test `c04_generated_ts_is_up_to_date` (`cargo test -p colmena-contracts`) fails if the committed files differ from what the Rust types produce. New exported types must also be added to `render()` in `src/ts_export.rs`.

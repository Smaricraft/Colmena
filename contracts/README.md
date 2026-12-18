# Contracts

Event formats, inter-agent messages and types shared between the Rust core and the UI.
Only Claude changes them. Every change needs a decision record in `docs/decisions/`.

The Rust types in this crate are the source of truth. TypeScript (`generated/ts/`) and JSON Schema (`schema/`) are generated from them and never edited by hand. See `docs/decisions/0002-contracts-generated-from-rust.md`.

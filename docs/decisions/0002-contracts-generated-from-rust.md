# 0002: Contracts are defined in Rust and generated for everything else

- **Status:** Accepted
- **Date:** 2026-12-18
- **Owner:** Claude (orchestrator)

## Context

Events, inter-agent messages and the other shared types are used in three places:

- the Rust core and the Rust binaries (`colmena-hook`, `colmena-mcp`, adapters, `colmena-spec`);
- the TypeScript UI (`apps/desktop/src/`, `ui/`);
- any external adapter or tool that wants to talk to the core over the local channel (decision 0001).

If each side writes its own copy of the types, they drift and the bugs only show up at runtime.

## Decision

- **Rust is the single source of truth.** The `contracts/` folder is the `colmena-contracts` crate. Its types derive `serde` for the wire format.
- **TypeScript types are generated** from the Rust types (default tool: `ts-rs`) into `contracts/generated/ts/`. The UI imports only from there.
- **JSON Schema is generated** from the same types (default tool: `schemars`) into `contracts/schema/`, for external adapters and documentation.
- **Generated files are committed** and never edited by hand. A check (a test in the crate, later a CI step) regenerates them and fails if `git diff` is not empty. The check covers both outputs, because the two generators can read `serde` attributes differently.
- **Versioning:** every event and message carries a schema version. Adding optional fields is a minor change; removing or renaming a field, or changing its meaning, is a major change and needs a new decision record.
- Only Claude changes `contracts/`, as `AGENTS.md` already says. Changes to Tauri commands that use these types follow the same rule.

## Rejected alternatives

| Alternative | Why not |
| --- | --- |
| Hand-written types in Rust and in TypeScript | They drift; nothing catches it until runtime. |
| JSON Schema as the source, Rust generated from it | Generated Rust is less idiomatic and harder to review; the team that owns contracts works in Rust. |
| Protocol Buffers or another IDL | Binary and harder to debug for a local, low-volume channel; one more toolchain on Windows. |
| `tauri-specta` only | Covers Tauri commands, not the hook and MCP wire format. It can still be added later for typed commands on top of this decision. |

## Consequences

- The UI cannot use a new field until Claude adds it to `contracts/` and regenerates; UI tasks that need one depend on a contracts task first.
- Any PR that touches `contracts/` must include the regenerated TypeScript and JSON Schema, and gets Grok Bot's security review.
- The skeleton task has to set up the generation command; it goes into the "Commands" section of `AGENTS.md`.
- `ts-rs` and `schemars` are defaults, not commitments: the contracts-v1 task may swap them if they do not fit, with a note in this file.

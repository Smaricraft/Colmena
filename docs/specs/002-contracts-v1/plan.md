# Feature 002: plan

## Layout

```
contracts/
  src/lib.rs          re-exports, SCHEMA_VERSION
  src/event.rs        Event, Activity, EventSource, AgentRef, AgentKind
  src/message.rs      Message, MessageKind
  src/ids.rs          EventId, MessageId, TaskId, CriterionId, Timestamp
  src/validate.rs     parse_event, parse_message, ContractError
  src/ts_export.rs    render() for TS + schema, safe path check
  examples/export_ts.rs   writes generated/ts and schema (name kept for the AGENTS.md command)
  generated/ts/*.ts
  schema/event.schema.json, schema/message.schema.json
  fixtures/valid/*.json, fixtures/invalid/*.json
  tests/
```

## Technical choices

- **IDs and time:** `uuid` with `v7` and `serde`. For timestamps, use `time` with `serde` well-known RFC 3339, or plain `String` newtypes validated in `parse_*`. The task picks one and says why. In TypeScript they are all `string`.
- **Schema:** `schemars` 1.x. Generate one schema file per top-level type, and include nested definitions.
- **Validator for tests:** the `jsonschema` crate, as a dev-dependency only.
- **Workspace dependencies:** new crates go in `[workspace.dependencies]` in the root `Cargo.toml`. Claude is allowed to change the root.

## Ownership

Everything is in `contracts/`, plus root `Cargo.toml` and `Cargo.lock` for dependencies. That makes it critical code: the agent is Claude, and the PR needs Grok Bot's security review.

## Risks

- `ts-rs` and `schemars` read serde attributes slightly differently. That is why the fixtures are checked against the schema (C-19), and the TypeScript and the Rust types come from the same structs.

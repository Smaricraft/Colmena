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

## Wire format v1

Two documents travel between the hooks, the adapters, the core, the MCP switchboard and the UI: `Event` (what an agent is doing) and `Message` (an order, question, delivery or notice between agents). Decision `docs/decisions/0003-event-and-message-format-v1.md` explains the choices; spec `docs/specs/002-contracts-v1/spec.md` lists the criteria.

- JSON field names and enum values are `snake_case`.
- Optional fields are left out when they have no value. `criteria` is always written, and reads as empty when it is missing.
- Read documents only with `parse_event` and `parse_message`. Plain `serde` deserialization does not check the limits below.
- Examples of valid and invalid documents are in `fixtures/`. Invalid ones are named `<event|message>_<error code>[__detail].json`.

### `Event`

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `v` | integer | yes | Major version of the format, always `1`. |
| `id` | `EventId` | yes | Unique id: a lowercase, hyphenated UUID v7. |
| `time` | `Timestamp` | yes | When it happened: `YYYY-MM-DDTHH:MM:SS.mmmZ`, UTC, 3 fractional digits. |
| `agent` | `AgentRef` | yes | The agent that did it. |
| `agent.id` | string | yes | Stable id of the agent in this Colmena session. |
| `agent.kind` | `AgentKind` | yes | `claude_code`, `cursor`, `grok_build`, `opencode`, `copilot`, `antigravity`, `gemini`, `codex` or `other`. |
| `agent.name` | string | yes | Name shown in the UI. |
| `parent_agent` | string | no | Id of the parent agent, set only for subagents. |
| `source` | `EventSource` | yes | Which adapter produced it: `hook`, `acp`, `mcp`, `core`, `demo` or `unknown`. |
| `kind` | `EventKind` | yes | The vision's event "type": `session_started`, `session_ended`, `tool_started`, `tool_finished`, `permission_requested`, `permission_resolved`, `subagent_started`, `subagent_finished`, `message`, `error`, `note` or `unknown`. |
| `tool` | string | no | Tool or command name the adapter saw, for example `Edit` or `Bash`. |
| `activity` | `Activity` | yes | What the agent is doing now; see the posture table. |
| `text` | string | yes | Short human summary, the floating card's "last action". Never file contents; adapters truncate it. |
| `task` | `TaskId` | no | Task the agent is working on. |
| `branch` | string | no | Git branch the agent is working on. |
| `worktree` | string | no | Git worktree the agent is working in. |
| `criteria` | `CriterionId[]` | no | Acceptance criteria the event touches, such as `C-14`. |
| `message` | `MessageId` | no | The message the event is about, for `message` events. |

### `Message`

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `v` | integer | yes | Major version of the format, always `1`. |
| `id` | `MessageId` | yes | Unique id: a lowercase, hyphenated UUID v7. |
| `time` | `Timestamp` | yes | When it was sent, same form as in `Event`. |
| `from` | string | yes | Id of the sending agent. |
| `to` | string | yes | Id of the receiving agent. |
| `kind` | `MessageKind` | yes | `order`, `question`, `delivery` or `notice`. |
| `text` | string | yes | The message itself. |
| `task` | `TaskId` | no | Task the message is about. |
| `branch` | string | no | Git branch the message is about. |
| `criteria` | `CriterionId[]` | no | Acceptance criteria the message affects. |
| `reply_to` | `MessageId` | no | The message this one answers, for example the order a delivery completes. |

Order documents by `time`, then by arrival. Do not order them by `id`: UUID v7 is not strictly monotonic within one millisecond.

### Activity and posture

`Activity` maps one-to-one to the postures of the 3D world (decision 0003).

| Activity | Posture |
| --- | --- |
| `editing` | Typing |
| `running` | Typing |
| `reading` | Magnifier |
| `planning` | Whiteboard |
| `delegating` | Envelope |
| `waiting_permission` | Yellow question mark |
| `failed` | Red cross |
| `idle` | Kitchen or sofa |

### Limits

`parse_event` and `parse_message` reject a document that breaks any of these, with a typed `ContractError`. Lengths count Unicode scalar values. The constants are in `src/limits.rs`, and the JSON Schema states the same limits where it can.

| Rule | Limit |
| --- | --- |
| Document size | At most 64 KiB (65536 bytes), checked before parsing. |
| `Event.text` | At most 500 characters. Control characters other than `\n` and `\t` are refused. |
| `Message.text` | At most 4000 characters, same characters as `Event.text`. |
| `criteria` | At most 50 items, each `C-` and 2 to 4 ASCII digits. |
| `agent.id`, `parent_agent`, `from`, `to` | 1 to 200 characters, no control characters. |
| `agent.name`, `task` | 1 to 200 characters, no control characters (beyond spec 002). |
| `branch`, `worktree`, `tool` | At most 255 characters, no control characters. |
| `id`, `message`, `reply_to` | A lowercase, hyphenated UUID with version 7. |
| `time` | Exactly `YYYY-MM-DDTHH:MM:SS.mmmZ`, and a real date and time. |

Error messages escape control characters and are shortened, so echoed input cannot carry terminal escapes into logs.

### Rules stricter than spec 002

Adapter authors should know these rules, because spec 002 does not list them:

- `agent.name` and `task` must be 1 to 200 characters long.
- Ids, names, `parent_agent`, `task`, `branch`, `worktree` and `tool` refuse every control character, `\n` and `\t` included. Only `text` allows newline and tab.
- `check_relative_path`, used by the generator's writer, also refuses `:` and `\` inside a path component, and the empty path, so it behaves the same on Windows and on other platforms.
- The JSON Schema cannot reject impossible dates such as `2026-02-30`, nor check the 64 KiB size limit, and it lists only today's values of the open enums. Validation in Rust (`parse_event` and `parse_message`) is authoritative. The schema is for documentation and early checks.

### Bus items and frames

The core's event bus (spec 003) carries the two documents wrapped in `BusItem`, and hands them to subscribers, such as the UI, as `BusFrame`. Both are adjacently tagged, with `type` and `data`:

| Type | `type` | `data` |
| --- | --- | --- |
| `BusItem` | `event` | An `Event` |
| `BusItem` | `message` | A `Message` |
| `BusFrame` | `item` | A `BusItem` |
| `BusFrame` | `lagged` | `{ "missed": <number> }`: the subscriber was too slow and its oldest unread items were dropped |
| `BusFrame` | `snapshot_end` | None: the history snapshot is complete, every later item is live |

`validate_event` and `validate_message` check the same rules as `parse_event` and `parse_message` (and `v`) on values that are already built. `BusItem::validate` calls the right one, and the bus validates every item before it is published. Schemas: `schema/bus_item.schema.json` and `schema/bus_frame.schema.json`.

## Versioning

`SCHEMA_VERSION` is `1`, and every document carries it in `v`.

- Parsing reads `v` first. Any other value, or a missing `v`, is a version error, even when the rest of the document is not valid v1.
- Unknown fields are accepted and ignored, so adding an optional field is a minor change (decisions 0002 and 0003). There is no `deny_unknown_fields`.
- `AgentKind`, `EventSource` and `EventKind` are open: an unknown value reads as `other` or `unknown`, so a new value is a minor change. The JSON Schema lists only the values known today.
- `Activity` and `MessageKind` are closed: a new value is a major change.
- Removing or renaming a field, or changing its meaning, is a major change and needs a new decision record.

## Regenerating the TypeScript and the JSON Schema

The same command writes `generated/ts/` and `schema/`:

```
cargo run -p colmena-contracts --example export_ts
```

`c04_generated_ts_is_up_to_date` and `c19_generated_schema_is_up_to_date` fail on drift, and `c18_no_orphan_ts_files` and `c19_generated_schema_is_up_to_date` on files that no type produces. Every nested type of `AppInfo`, `Event`, `Message` and `BusFrame` is exported automatically; a new top-level type must be added to the roots in `render()`. The writer refuses absolute, drive, UNC and `..` paths.

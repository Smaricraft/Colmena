# Feature 002: Contracts v1, event and message formats

- **Status:** Ready
- **Stories:** US-05, US-06 (and the base for US-02, US-07 and US-09)
- **Decisions:** 0002 (contracts generated from Rust), 0003 (event and message format v1)

## Summary

The `colmena-contracts` crate gains the two wire types every later feature uses:

- `Event`: what an agent is doing;
- `Message`: an order, question, delivery or notice between agents.

Each comes with validated parsing, generated TypeScript, generated JSON Schema and example fixtures. This feature also hardens the generator, as Grok Bot suggested in its review of PR #11.

No behaviour yet. Nothing sends or stores events until feature 003.

## Acceptance criteria

Every criterion needs a test whose name or doc comment contains its id. All code lives in `contracts/`.

### Types

- **C-14:** `Event` has these fields:
  - `v: u32`;
  - `id: EventId` (UUID v7 string);
  - `time: Timestamp` (RFC 3339 UTC with milliseconds);
  - `agent: AgentRef`;
  - `parent_agent: Option<String>` (set for subagents);
  - `source: EventSource` (`hook`, `acp`, `mcp`, `core`, `demo` or `unknown`);
  - `kind: EventKind`, the vision's event "type": `session_started`, `session_ended`, `tool_started`, `tool_finished`, `permission_requested`, `permission_resolved`, `subagent_started`, `subagent_finished`, `message`, `error`, `note` or `unknown`;
  - `tool: Option<String>`, the tool or command name the adapter saw, for example `Edit` or `Bash`;
  - `activity: Activity` (`editing`, `running`, `reading`, `planning`, `delegating`, `waiting_permission`, `failed` or `idle`);
  - `text: String`;
  - `task: Option<TaskId>`, `branch: Option<String>`, `worktree: Option<String>`;
  - `criteria: Vec<CriterionId>`;
  - `message: Option<MessageId>`.

  `AgentRef` is `{ id: String, kind: AgentKind, name: String }`. `AgentKind` is `claude_code`, `cursor`, `grok_build`, `opencode`, `copilot`, `antigravity`, `gemini`, `codex` or `other`.

  JSON uses `snake_case` for field names and enum values.

  `Option` fields are omitted from JSON when `None`, using `skip_serializing_if` and `default`, and they are optional in TypeScript (`#[ts(optional)]`). `criteria` defaults to empty.

  Enum evolution, from decision 0003:
  - `Activity` and `MessageKind` are closed, so a new value is a major change.
  - `AgentKind`, `EventSource` and `EventKind` deserialize unknown values to their `other` (`AgentKind`) or `unknown` variant, which carries `#[serde(other)]`, so a new value is a minor change. Test `c14_unknown_enum_values_fall_back` covers an unknown `kind`, `source` and `agent.kind`.

  Test `c14_event_round_trip`: a full and a minimal event serialize, then deserialize, unchanged.
- **C-15:** `Message` has these fields:
  - `v: u32`, `id: MessageId`, `time: Timestamp`;
  - `from: String` and `to: String` (agent ids);
  - `kind: MessageKind` (`order`, `question`, `delivery` or `notice`);
  - `text: String`;
  - `task: Option<TaskId>`, `branch: Option<String>`;
  - `criteria: Vec<CriterionId>`;
  - `reply_to: Option<MessageId>`.

  Test `c15_message_round_trip`, for each kind.

### Parsing and validation

- **C-16:** `parse_event(&str)` and `parse_message(&str)` return the type or a typed error. Each rule has its own test, `c16_…`. They reject:
  - input larger than 64 KiB, before any parsing;
  - `text` longer than 500 Unicode scalar values (`Message.text`: 4000), or with control characters other than `\n` and `\t`;
  - more than 50 `criteria`, or a criterion id that is not `C-` followed by 2 to 4 ASCII digits (`[0-9]`, not `\d`);
  - an agent id or `from`/`to` that is empty or longer than 200 characters;
  - `branch`, `worktree` or `tool` with control characters, or longer than 255 characters;
  - an id that is not a UUID with version 7;
  - a `time` that is not exactly `YYYY-MM-DDTHH:MM:SS.mmmZ` (UTC, 3 fractional digits), or that is not a real date and time (for example month 13 or hour 25).
- **C-17:** Versioning: `SCHEMA_VERSION` is `1`.
  - Parsing first reads only `v`. A document with a different `v`, even one that is otherwise invalid for v1, is rejected with a "version" error, not a generic parse error.
  - A document with an unknown extra field is accepted, and the field is ignored. This is the forward compatibility of decision 0003.
  - Deeply nested or truncated JSON returns an error and never panics.

  Tests: `c17_rejects_other_major`, `c17_ignores_unknown_fields` and `c17_malformed_input_no_panic`.

### Generation

- **C-18:** TypeScript for every exported type (`AppInfo`, `Event`, `Message` and their nested types) is generated into `contracts/generated/ts/`. The existing test `c04_generated_ts_is_up_to_date` keeps its name, for traceability to spec 001, and now covers every type. A new test, `c18_no_orphan_ts_files`, fails if a `.ts` file in that folder is not produced by `render()`.
- **C-19:** JSON Schema for `Event` and `Message` is generated with `schemars` into `contracts/schema/event.schema.json` and `contracts/schema/message.schema.json`, through the same export example. The schema carries the same length, pattern and count limits as C-16, as far as JSON Schema can express them, through `schemars` attributes. `c19_generated_schema_is_up_to_date` checks drift and orphan files. `c19_fixtures_match_schema` validates every fixture against the schema, using the `jsonschema` crate as a dev-dependency with `default-features = false`, so it does not fetch remote references.
- **C-20:** The code that writes generated files (the export example, through one shared function in the crate) refuses any relative path that has a `Component::Prefix`, `RootDir` or `ParentDir`. That covers absolute paths, Windows drive and UNC paths, and `..`. Unit test `c20_rejects_unsafe_paths`, with one case for each.

### Fixtures and docs

- **C-21:** `contracts/fixtures/` has one valid event per `Activity` and one valid message per `MessageKind`, plus at least three invalid documents, each named after the rule it breaks. Tests `c21_valid_fixtures_parse` and `c21_invalid_fixtures_fail`.
- **C-22:** `contracts/README.md` describes every field of `Event` and `Message`, the activity-to-posture table from decision 0003, the size limits, the versioning rule and the regenerate command. It keeps its existing text.

## Out of scope

- Sending, storing or showing events: that is feature 003.
- The IPC handshake types of decision 0001: they come with the feature that adds the channel.
- MCP tool schemas (`delegate`, `ask` and `deliver`): feature 008.

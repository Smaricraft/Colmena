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
  - `source: EventSource` (`hook`, `acp`, `mcp`, `core` or `demo`);
  - `activity: Activity` (`editing`, `running`, `reading`, `planning`, `delegating`, `waiting_permission`, `failed` or `idle`);
  - `text: String`;
  - `task: Option<TaskId>`, `branch: Option<String>`, `worktree: Option<String>`;
  - `criteria: Vec<CriterionId>`;
  - `message: Option<MessageId>`.

  `AgentRef` is `{ id: String, kind: AgentKind, name: String }`. `AgentKind` is `claude_code`, `cursor`, `grok_build`, `opencode`, `copilot`, `antigravity`, `gemini`, `codex` or `other`. JSON uses `snake_case` for field names and enum values.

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
  - `text` longer than 500 characters (`Message.text`: 4000);
  - criterion ids that do not match `^C-\d{2,4}$`;
  - empty agent ids, or ids longer than 200 characters;
  - branch or worktree values with control characters, or longer than 255 characters;
  - malformed UUIDs or timestamps.
- **C-17:** Versioning: `SCHEMA_VERSION` is `1`.
  - A document with a different `v` is rejected with a "version" error.
  - A document with an unknown extra field is accepted, and the field is ignored. This is the forward compatibility of decision 0003.
  - Deeply nested or truncated JSON returns an error and never panics.

  Tests: `c17_rejects_other_major`, `c17_ignores_unknown_fields` and `c17_malformed_input_no_panic`.

### Generation

- **C-18:** TypeScript for every exported type (`AppInfo`, `Event`, `Message` and their nested types) is generated into `contracts/generated/ts/`. `c18_generated_ts_is_up_to_date` replaces `c04_generated_ts_is_up_to_date`, which stays as an alias or keeps its name; the PR says which. It also fails if a `.ts` file in that folder is not produced by `render()`.
- **C-19:** JSON Schema for `Event` and `Message` is generated with `schemars` into `contracts/schema/event.schema.json` and `contracts/schema/message.schema.json`, through the same export example. `c19_generated_schema_is_up_to_date` checks drift and orphan files. `c19_fixtures_match_schema` validates every fixture against the schema, using a JSON Schema validator as a dev-dependency.
- **C-20:** The export refuses any output path that is absolute or contains `..`, both in `render()` and in the export example. Unit test `c20_rejects_unsafe_paths`.

### Fixtures and docs

- **C-21:** `contracts/fixtures/` has one valid event per `Activity` and one valid message per `MessageKind`, plus at least three invalid documents, each named after the rule it breaks. Tests `c21_valid_fixtures_parse` and `c21_invalid_fixtures_fail`.
- **C-22:** `contracts/README.md` describes every field of `Event` and `Message`, the activity-to-posture table from decision 0003, the size limits, the versioning rule and the regenerate command. It keeps its existing text.

## Out of scope

- Sending, storing or showing events: that is feature 003.
- The IPC handshake types of decision 0001: they come with the feature that adds the channel.
- MCP tool schemas (`delegate`, `ask` and `deliver`): feature 008.

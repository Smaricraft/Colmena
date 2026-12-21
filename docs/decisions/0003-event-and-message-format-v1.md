# 0003: Event and message format v1

- **Status:** Accepted
- **Date:** 2026-12-21
- **Owner:** Claude (orchestrator)

## Context

Every later feature reads or writes two things: **events** (what an agent is doing) and **messages** (orders and replies between agents through the MCP switchboard). The vision fixes their content:

- An **event** has an agent, a type, an activity and short text, plus a task, a branch, criteria, a message and a time.
- A **message** has a sender, a receiver, a kind (order, question, delivery or notice), text, a task, a branch, the affected criteria and a time.

Decision 0002 says these types are written in Rust and generated for TypeScript and JSON Schema. Grok Bot's review of PR #11 asked about strict schema validation (`deny_unknown_fields`) and about hardening the generator.

## Decision

- **Two top-level wire types,** `Event` and `Message`. An event's vision "type" is `kind` (`EventKind`), plus an optional `tool` name. The floating card's "last action" is the event's `text`. Each one carries `v`, the schema major version, which is `1` for now. Field names and enum values are `snake_case` in JSON.
- **The activity is a closed enum** that maps one-to-one to the world's postures:
  - `editing` and `running` (typing);
  - `reading` (magnifier);
  - `planning` (whiteboard);
  - `delegating` (envelope);
  - `waiting_permission` (yellow question mark);
  - `failed` (red cross);
  - `idle` (kitchen or sofa).
- **IDs** for events and messages are UUID v7 strings. **Timestamps** are always `YYYY-MM-DDTHH:MM:SS.mmmZ` (UTC, 3 fractional digits), so they sort correctly as text. Ordering uses `time` and then arrival order, not the id: v7 is not strictly monotonic within one millisecond.
- **Enum evolution:** `Activity` and `MessageKind` are closed, so a new value is a major change: the world and the alerts depend on them. `AgentKind`, `EventSource` and `EventKind` have a `#[serde(other)]` fallback, so a new value is a minor change.
- **Limits:** each document is at most 64 KiB and has at most 50 criteria. `text` has no control characters other than newline and tab, so terminal escapes cannot reach the UI or the logs.
- **Privacy:** an event's `text` is a short human summary, limited to 500 characters. It never carries file contents. The core rejects longer text, so adapters must truncate.
- **Validation:** `parse_event` and `parse_message` deserialize, check that `v` matches the major version, and check every field rule listed in spec 002, C-16: size and count limits, criterion ids, agent ids, control characters, UUID version and the timestamp form. Producers and consumers both use these functions.
- **No `deny_unknown_fields`.** Decision 0002 makes adding an optional field a minor change. Rejecting unknown fields would turn every minor change into a break between the app and older hooks. Instead, unknown fields are ignored, known fields are validated strictly, and a different major version is rejected. The cost is that an older reader drops the unknown fields if it re-serializes a document. That is acceptable, because the core is the only writer of stored events.
- **Generator hardening:**
  - the writer rejects paths with a drive or UNC prefix, a root or `..` (spec 002, C-20);
  - the drift tests also fail on orphan generated files;
  - JSON Schema is generated with `schemars` next to the TypeScript.

## Rejected alternatives

| Alternative | Why not |
| --- | --- |
| A free-text `activity` | The world could not map it to a posture, and every adapter would invent values. |
| `deny_unknown_fields` | It breaks the minor-version rule of decision 0002. A different major version is rejected anyway. |
| Integer timestamps | They are harder to read in logs and fixtures. The fixed RFC 3339 form sorts as text too. |
| UUID v4 | v7 embeds the creation time, which helps when reading logs and indexes. Ordering still uses `time`. |
| One generic `Envelope` type | It adds a layer without adding information for v1. It can come later as a minor change. |

## Consequences

- Hooks, ACP adapters, the core, the MCP switchboard and the UI all share one validated format from feature 003 on.
- Adding an activity value is a major change, because the world must learn the new posture.
- A message's `reply_to` links answers to orders. That is what the "unanswered order" and "loop" alerts in feature 010 need.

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

- **Two top-level wire types,** `Event` and `Message`. Each one carries `v`, the schema major version, which is `1` for now. Field names and enum values are `snake_case` in JSON.
- **The activity is a closed enum** that maps one-to-one to the world's postures:
  - `editing` and `running` (typing);
  - `reading` (magnifier);
  - `planning` (whiteboard);
  - `delegating` (envelope);
  - `waiting_permission` (yellow question mark);
  - `failed` (red cross);
  - `idle` (kitchen or sofa).
- **IDs** for events and messages are UUID v7 strings, which are ordered by time. **Timestamps** are RFC 3339 UTC strings with milliseconds.
- **Privacy:** an event's `text` is a short human summary, limited to 500 characters. It never carries file contents. The core rejects longer text, so adapters must truncate.
- **Validation:** `parse_event` and `parse_message` deserialize, check that `v` matches the major version, and check the field rules: criterion ids like `C-07`, non-empty agent ids, no control characters in branch names, and the size limits. Producers and consumers both use these functions.
- **No `deny_unknown_fields`.** Decision 0002 makes adding an optional field a minor change. Rejecting unknown fields would turn every minor change into a break between the app and older hooks. Instead, unknown fields are ignored, known fields are validated strictly, and a different major version is rejected.
- **Generator hardening:**
  - export paths must be relative and must not contain `..`;
  - the drift tests also fail on orphan generated files;
  - JSON Schema is generated with `schemars` next to the TypeScript.

## Rejected alternatives

| Alternative | Why not |
| --- | --- |
| A free-text `activity` | The world could not map it to a posture, and every adapter would invent values. |
| `deny_unknown_fields` | It breaks the minor-version rule of decision 0002. A different major version is rejected anyway. |
| Integer timestamps | They are harder to read in logs and fixtures. RFC 3339 sorts as text too. |
| UUID v4 | It is not time-ordered. v7 keeps events sortable by id. |
| One generic `Envelope` type | It adds a layer without adding information for v1. It can come later as a minor change. |

## Consequences

- Hooks, ACP adapters, the core, the MCP switchboard and the UI all share one validated format from feature 003 on.
- Adding an activity value is a major change, because the world must learn the new posture.
- A message's `reply_to` links answers to orders. That is what the "unanswered order" and "loop" alerts in feature 010 need.

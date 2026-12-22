# 0006: Switchboard wire types

- **Status:** Accepted
- **Date:** 2026-12-22
- **Owner:** Claude (orchestrator)

## Context

`contracts/README.md` requires a decision record for every contract change. Feature 008 lets `colmena-mcp`, a separate process that each agent starts, ask the core to delegate, ask, deliver and read an inbox. Until now the pipe of decision 0001 only carried events one way (feature 005).

## Decision

- **`SwitchboardRequest { v, id, token, call }` and `SwitchboardResponse { v, id, result }`,** with `SwitchboardCall` and `SwitchboardResult` adjacently tagged (`tag = "type"`, `content = "data"`, `snake_case`), as decision 0004 does for `BusItem`.
- **One request per connection.** A connection whose `IpcHello` says `client: mcp` carries one request and gets one response, then closes. Hook connections do not change.
- **Identity by token.** The request carries a per-launch token, not a task or an agent id. The core maps the token to the repository, the task and the agent id.
- **Tagged results:** `SwitchboardOk` is adjacently tagged too (`delegated`, `sent`, `inbox`), never an untagged union.
- **Addressed to tasks:** messages are routed to `(repo, task)` endpoints. Agent ids in `Message.from` and `to` are for display, because a Claude Code agent id changes with each session.
- **Error codes are an open enum** with a `#[serde(other)]` fallback, so a new code is a minor change.
- **`Message` does not change.** Tests named in a delivery go into the text under a fixed `Tests:` heading. A text over 4,000 characters is cut in the bus copy, and the recipient gets the full text through its prompt and inbox.

## Rejected alternatives

| Alternative | Why not |
| --- | --- |
| One long-lived connection per `colmena-mcp` | It conflicts with feature 005's per-line deadline and item cap, and a stuck agent would hold a pipe instance. |
| Identify the caller by `COLMENA_TASK` | Task slugs repeat across repositories, and the bus agent id is not known to the agent. |
| Add a `tests` field to `Message` | Not needed for v1. It can come later as a minor change. |
| Raise `Message.text` above 4,000 characters | It would change validation for every producer. The prompt carries the full text instead. |

## Consequences

- `colmena-ipc-client` gains a request and response call (feature 008, C-155).
- The switchboard state lives in memory in the core and is lost when the app closes, in v1.

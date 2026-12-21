# 0004: Bus frames and IPC handshake contracts

- **Status:** Accepted
- **Date:** 2026-12-21
- **Owner:** Claude (orchestrator)

## Context

`contracts/README.md` requires a decision record for every contract change. Two features add wire types on top of `Event` and `Message` (decision 0003):

- **Feature 003, the event bus:** what is published and what a subscriber receives, including the history snapshot and lag notices.
- **Feature 005, the local IPC channel:** the first line a client sends and the server's answer (decision 0001).

## Decision

- **`BusItem`:** what can be published. It is `{"type":"event","data":Event}` or `{"type":"message","data":Message}`.
- **`BusFrame`:** what a subscriber receives. It is one of:
  - `{"type":"item","data":BusItem}`;
  - `{"type":"lagged","data":{"missed":n}}`;
  - `{"type":"snapshot_end"}`.

  A subscriber first gets its snapshot as `item` frames, then one `snapshot_end`, then live items. `lagged` comes right before the next item after its queue overflowed.
- **Encoding:** both use serde's adjacent tagging (`tag = "type"`, `content = "data"`, `snake_case`).
  - Every variant has the same two keys, so TypeScript gets a clean discriminated union.
  - The payload is never mixed with the tag, so a future field in `Event` can never collide with `type`.
- **Version:** these wrappers carry no `v`. The `Event` or `Message` inside carries it, and `validate_event` and `validate_message` check it on built values too, so a bus item can never hold a different major version.
- **IPC handshake (spec 005, C-41):**
  - `IpcHello { v, client, client_version }`. `client` is `hook`, `mcp` or `unknown`, and `unknown` is the `#[serde(other)]` fallback.
  - `IpcWelcome { v, ok, reason? }`.
  - The hello is parsed version-first, like C-17, so a client of another major version gets a clear `ok: false` and not a parse error.
- **Evolution:**
  - a new `BusFrame` or `BusItem` variant is a major change, because consumers switch on `type`;
  - a new field inside `lagged` or the IPC types is a minor change;
  - a new `IpcClient` value is a minor change, thanks to the fallback.

## Rejected alternatives

| Alternative | Why not |
| --- | --- |
| Internal tagging (`{"type":"event", ...event fields}`) | It mixes the tag into the payload, and it breaks if `Event` ever gains a `type` field. |
| Untagged unions | Consumers would have to guess the type from the fields that are present. That is fragile, and the TypeScript is poor. |
| A `v` on every frame | It repeats what the inner document already carries. The frames only travel between the core and the UI, which ship together. |
| Sending the lag count as a separate side channel | It is harder to keep in order. In-band `lagged` lands exactly where the gap is. |

## Consequences

- The UI (feature 003 T2) switches on `frame.type` and `item.type`.
- The IPC types are added by feature 005 T1, under this decision, with no new record needed.
- Removing or renaming a variant needs a new decision record.

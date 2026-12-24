# Feature 008: plan

## Approach

1. **Contracts first** (T1): the request and response types that `colmena-mcp` and the core exchange over the pipe.
2. **The core owns the switchboard** (T2): identity, roles, validation, caps, framing, the message log and inboxes. The app only implements a narrow host trait (spawn a task, send a prompt), so `src-tauri` stays thin and holds no security logic.
3. **A small, hand-written MCP server** (T3). It needs four methods, so a full SDK would add more code to review than it saves.
4. **Agents get the tools at launch** (T4): `mcpServers` in ACP `session/new`, and `--mcp-config` for Claude Code.
5. **The app wires the host and a pause toggle** (T5). End-to-end last (T6).

## Key choices

- **One short pipe connection per tool call.** A long `inbox` wait holds one connection, and the hook path is unchanged.
- **Per-launch tokens** instead of trusting `COLMENA_TASK`. Task slugs repeat across repositories, and the bus agent id for an ACP session is only known to Colmena.
- **One level of delegation in v1,** with caps of 4 running delegates and 30 delegations an hour per orchestrator, plus a pause toggle.
- **Messages keep the 4,000-character contract limit.** The full order goes only into the prompt.
- **A cursor-based inbox,** so a cut-short call loses nothing.
- **Framing** of every relayed text, with escaped marker lines.

## Risks

| Risk | Mitigation |
| --- | --- |
| MCP clients differ in handshake details | Accept any protocol version, and record handshake fixtures from Claude Code, Grok Build and OpenCode (C-163). |
| A runaway orchestrator spends the user's quota | Depth 1, caps and the pause toggle (C-158, C-162, C-167). |
| Prompt injection between agents | Framing (C-162). The spec says it is only a mitigation. |
| A hook burst starves an `inbox` call | C-156 concurrency rules and test `c156_hook_burst_does_not_starve_inbox`. |
| A wrong Claude Code agent id when two repositories share a task slug | Documented limit (C-157). A future hook field can carry the token. |

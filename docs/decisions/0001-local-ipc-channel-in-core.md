# 0001: Local IPC channel in the core

- **Status:** Accepted
- **Date:** 2026-12-18
- **Owner:** Claude (orchestrator)

## Context

The vision rejects "a separate HTTP server" because the core and the UI talk directly inside Tauri. That holds for the UI, but two parts of Colmena run in processes that Tauri's IPC cannot reach:

- **Claude Code hooks** are commands that Claude Code itself starts on each hook (tool use, subagent start, stop…). They run outside the Colmena process.
- **The MCP switchboard** (`delegate`, `ask`, `deliver`) is an MCP server that the agent starts over stdio, so it is also a separate process.

Both need to send events to the core and, for MCP, get answers back. ACP agents are different: the core spawns them and talks to them over their stdio, so they need no extra channel.

## Decision

The core exposes **one local IPC endpoint** for external Colmena processes:

- **Transport:** a named pipe on Windows (`\\.\pipe\colmena-<user>`, refined in spec 005 C-42 to `colmena-<user>-<sidhash>` so that sanitised user names cannot collide); a Unix domain socket in the app data folder on macOS and Linux later. The `interprocess` crate is the default choice; the skeleton task may confirm or replace it.
- **Access:** current user only. On Windows the pipe gets an explicit DACL for the current user and rejects remote clients (`PIPE_REJECT_REMOTE_CLIENTS`). The core creates the pipe with `FILE_FLAG_FIRST_PIPE_INSTANCE`, so it fails loudly instead of sharing a name that another process grabbed first, and clients check that the pipe server runs as the same user. On Unix the socket file is `0600`, in a short path to stay under the socket path length limit (about 100 bytes).
- **Protocol:** JSON Lines. Every line is one contract type from `contracts/` (decision 0002) and carries the schema version. The first line of a connection is a handshake with the client kind (`hook`, `mcp`) and the protocol version; the core closes connections with an unknown major version.
- **Clients:** `colmena-hook` (`adapters/claude-hooks/`) and `colmena-mcp` (`mcp/`). Both are small Rust binaries, so the same code works on every OS with no per-OS scripts.
- **Never block an agent:** if the core is not running or does not answer within a short timeout (target: 200 ms for hooks), `colmena-hook` exits successfully and drops the event. A hook must never slow down or break Claude Code.
- **UI ↔ core** keeps using Tauri commands and events. No HTTP server is added anywhere.

## Rejected alternatives

| Alternative | Why not |
| --- | --- |
| Localhost HTTP or WebSocket server | Port conflicts, Windows firewall prompts, and any local process or web page could reach it (CSRF, DNS rebinding) unless we add tokens and origin checks. It is the "separate HTTP server" the vision already rejected. |
| Spool folder with files the core polls | Latency, cleanup, and partial writes on Windows; no way for MCP to get an answer back. |
| Tauri IPC only | Only reachable from the webview, not from processes started by the agents. |
| Reading the agents' terminal output | Already rejected in the vision: fragile and unordered. |

## Consequences

- The vision's rule becomes precise: **no HTTP server**; the UI uses Tauri IPC and external Colmena processes use the local pipe.
- The core owns a small server loop and must handle many short-lived hook connections; this needs a load test (many hooks per second) in its spec.
- `colmena-hook` and `colmena-mcp` must find the pipe name without configuration: it is derived from the user name, with an environment variable override for tests.
- Events produced while Colmena is closed are lost in v1. Buffering them is a possible v2 improvement.
- Security review by Grok Bot applies to this code, since it lives in `core/`.

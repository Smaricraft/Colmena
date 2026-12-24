import type {
  OfficeActivity,
  OfficeAgentKind,
  OfficeEventKind,
  OfficeMessageKind,
} from "./types.ts";

export const ACTIVITIES: readonly OfficeActivity[] = [
  "editing",
  "running",
  "reading",
  "planning",
  "delegating",
  "waiting_permission",
  "failed",
  "idle",
] as const;

export const AGENT_KINDS: readonly OfficeAgentKind[] = [
  "claude_code",
  "cursor",
  "grok_build",
  "opencode",
  "copilot",
  "antigravity",
  "gemini",
  "codex",
  "other",
] as const;

export const EVENT_KINDS: readonly OfficeEventKind[] = [
  "session_started",
  "session_ended",
  "tool_started",
  "tool_finished",
  "permission_requested",
  "permission_resolved",
  "subagent_started",
  "subagent_finished",
  "message",
  "error",
  "note",
  "unknown",
] as const;

export const MESSAGE_KINDS: readonly OfficeMessageKind[] = [
  "order",
  "question",
  "delivery",
  "notice",
] as const;
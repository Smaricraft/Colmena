import type { OfficeActivity, OfficeAgentKind, OfficeStateGroup } from "./types.ts";

const ACTIVITY_TO_GROUP: Record<OfficeActivity, OfficeStateGroup> = {
  waiting_permission: "waiting",
  failed: "failed",
  editing: "active",
  running: "active",
  reading: "active",
  planning: "active",
  delegating: "active",
  idle: "idle",
};

const ACTIVITY_LABELS: Record<OfficeActivity, string> = {
  waiting_permission: "Waiting for permission",
  failed: "Failed",
  editing: "Editing",
  running: "Running a command",
  reading: "Reading",
  planning: "Planning",
  delegating: "Handing out work",
  idle: "Free",
};

const AGENT_KIND_LABELS: Record<OfficeAgentKind, string> = {
  claude_code: "Claude Code",
  cursor: "Cursor",
  grok_build: "Grok Build",
  opencode: "OpenCode",
  copilot: "Copilot",
  antigravity: "Antigravity",
  gemini: "Gemini",
  codex: "Codex",
  other: "Other agent",
};

export function stateGroup(activity: OfficeActivity | string): OfficeStateGroup {
  if (Object.hasOwn(ACTIVITY_TO_GROUP, activity)) {
    return ACTIVITY_TO_GROUP[activity as OfficeActivity];
  }
  return "idle";
}

export function activityLabel(activity: OfficeActivity | string): string {
  if (Object.hasOwn(ACTIVITY_LABELS, activity)) {
    return ACTIVITY_LABELS[activity as OfficeActivity];
  }
  return activity;
}

export function agentKindLabel(kind: OfficeAgentKind | string): string {
  if (Object.hasOwn(AGENT_KIND_LABELS, kind)) {
    return AGENT_KIND_LABELS[kind as OfficeAgentKind];
  }
  return "Other agent";
}

export const GROUP_ORDER: readonly OfficeStateGroup[] = [
  "waiting",
  "failed",
  "active",
  "idle",
] as const;
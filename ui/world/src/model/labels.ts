import type { Marker, Posture } from "./types.ts";

export const ACTIVITIES = [
  "editing",
  "running",
  "reading",
  "planning",
  "delegating",
  "waiting_permission",
  "failed",
  "idle",
] as const;

const ACTIVITY_LABELS: Record<string, string> = {
  waiting_permission: "Waiting for permission",
  failed: "Failed",
  editing: "Editing",
  running: "Running a command",
  reading: "Reading",
  planning: "Planning",
  delegating: "Handing out work",
  idle: "Free",
};

const AGENT_KIND_LABELS: Record<string, string> = {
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

const POSTURE_MARKER: Record<
  string,
  { posture: Posture; marker: Marker }
> = {
  editing: { posture: "typing", marker: null },
  running: { posture: "typing", marker: null },
  reading: { posture: "magnifier", marker: null },
  planning: { posture: "whiteboard", marker: null },
  delegating: { posture: "whiteboard", marker: null },
  waiting_permission: { posture: "sitting", marker: "question" },
  failed: { posture: "standing", marker: "cross" },
  idle: { posture: "sofa", marker: null },
};

const MESSAGE_COLORS: Record<string, string> = {
  order: "#2563eb",
  question: "#eab308",
  delivery: "#16a34a",
  notice: "#6b7280",
};

const FALLBACK_COLOR = "#6b7280";

export function activityLabel(activity: string): string {
  if (Object.hasOwn(ACTIVITY_LABELS, activity)) {
    return ACTIVITY_LABELS[activity];
  }
  return activity;
}

export function agentKindLabel(kind: string): string {
  if (Object.hasOwn(AGENT_KIND_LABELS, kind)) {
    return AGENT_KIND_LABELS[kind];
  }
  return "Other agent";
}

export function postureAndMarker(activity: string): {
  posture: Posture;
  marker: Marker;
} {
  if (Object.hasOwn(POSTURE_MARKER, activity)) {
    return POSTURE_MARKER[activity];
  }
  return { posture: "standing", marker: null };
}

export function messageColor(kind: string): string {
  if (Object.hasOwn(MESSAGE_COLORS, kind)) {
    return MESSAGE_COLORS[kind];
  }
  return FALLBACK_COLOR;
}
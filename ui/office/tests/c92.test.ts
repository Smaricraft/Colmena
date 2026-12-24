import { describe, expect, it } from "vitest";
import {
  ACTIVITIES,
  AGENT_KINDS,
  EVENT_KINDS,
  MESSAGE_KINDS,
  activityLabel,
  agentKindLabel,
  parseTime,
  relativeTime,
  stateGroup,
} from "../src/index.ts";

describe("c92_lists_match_spec", () => {
  it("ACTIVITIES matches the spec order", () => {
    expect([...ACTIVITIES]).toEqual([
      "editing",
      "running",
      "reading",
      "planning",
      "delegating",
      "waiting_permission",
      "failed",
      "idle",
    ]);
  });

  it("AGENT_KINDS matches the spec order", () => {
    expect([...AGENT_KINDS]).toEqual([
      "claude_code",
      "cursor",
      "grok_build",
      "opencode",
      "copilot",
      "antigravity",
      "gemini",
      "codex",
      "other",
    ]);
  });

  it("EVENT_KINDS matches the spec order", () => {
    expect([...EVENT_KINDS]).toEqual([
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
    ]);
  });

  it("MESSAGE_KINDS matches the spec order", () => {
    expect([...MESSAGE_KINDS]).toEqual([
      "order",
      "question",
      "delivery",
      "notice",
    ]);
  });
});

describe("c92_labels_and_groups", () => {
  const activityRows: Array<[string, string, string]> = [
    ["waiting_permission", "waiting", "Waiting for permission"],
    ["failed", "failed", "Failed"],
    ["editing", "active", "Editing"],
    ["running", "active", "Running a command"],
    ["reading", "active", "Reading"],
    ["planning", "active", "Planning"],
    ["delegating", "active", "Handing out work"],
    ["idle", "idle", "Free"],
  ];

  it.each(activityRows)(
    "activity %s maps to group %s and label %s",
    (activity, group, label) => {
      expect(stateGroup(activity)).toBe(group);
      expect(activityLabel(activity)).toBe(label);
    },
  );

  const kindRows: Array<[string, string]> = [
    ["claude_code", "Claude Code"],
    ["cursor", "Cursor"],
    ["grok_build", "Grok Build"],
    ["opencode", "OpenCode"],
    ["copilot", "Copilot"],
    ["antigravity", "Antigravity"],
    ["gemini", "Gemini"],
    ["codex", "Codex"],
    ["other", "Other agent"],
  ];

  it.each(kindRows)("kind %s label is %s", (kind, label) => {
    expect(agentKindLabel(kind)).toBe(label);
  });

  it("unknown activity falls back to idle group and raw label", () => {
    expect(stateGroup("custom_busy")).toBe("idle");
    expect(activityLabel("custom_busy")).toBe("custom_busy");
  });

  it("unknown kind falls back to Other agent", () => {
    expect(agentKindLabel("new_bot")).toBe("Other agent");
  });

  it("prototype keys on activity maps are not treated as activities", () => {
    expect(stateGroup("constructor")).toBe("idle");
    expect(activityLabel("constructor")).toBe("constructor");
    expect(stateGroup("toString")).toBe("idle");
    expect(activityLabel("toString")).toBe("toString");
  });

  it("prototype keys on kind maps are not treated as kinds", () => {
    expect(agentKindLabel("constructor")).toBe("Other agent");
    expect(agentKindLabel("toString")).toBe("Other agent");
  });
});

describe("c92_parse_time", () => {
  it("parses UTC Z suffix", () => {
    expect(parseTime("2026-12-22T10:00:00Z")).toBe(
      Date.parse("2026-12-22T10:00:00Z"),
    );
  });

  it("parses offset with fractional seconds", () => {
    expect(parseTime("2026-12-22T10:00:00.123+01:00")).toBe(
      Date.parse("2026-12-22T10:00:00.123+01:00"),
    );
  });

  it("rejects empty string", () => {
    expect(parseTime("")).toBeUndefined();
  });

  it("rejects date-only strings", () => {
    expect(parseTime("2026-12-22")).toBeUndefined();
  });

  it("rejects arbitrary text", () => {
    expect(parseTime("yesterday")).toBeUndefined();
  });
});

describe("c92_relative_time", () => {
  const now = 1_000_000_000_000;

  it("returns just now below 10 seconds", () => {
    expect(relativeTime(now - 9_000, now)).toBe("just now");
  });

  it("returns seconds at 10 seconds", () => {
    expect(relativeTime(now - 10_000, now)).toBe("10s ago");
  });

  it("returns seconds below 60", () => {
    expect(relativeTime(now - 59_000, now)).toBe("59s ago");
  });

  it("returns minutes at 60 seconds", () => {
    expect(relativeTime(now - 60_000, now)).toBe("1m ago");
  });

  it("returns minutes below one hour", () => {
    expect(relativeTime(now - 3_599_000, now)).toBe("59m ago");
  });

  it("returns hours at 3600 seconds", () => {
    expect(relativeTime(now - 3_600_000, now)).toBe("1h ago");
  });

  it("returns hours below one day", () => {
    expect(relativeTime(now - 86_399_000, now)).toBe("23h ago");
  });

  it("returns days at 86400 seconds", () => {
    expect(relativeTime(now - 86_400_000, now)).toBe("1d ago");
  });

  it("treats future times as just now", () => {
    expect(relativeTime(now + 60_000, now)).toBe("just now");
  });
});
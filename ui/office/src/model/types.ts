export type OfficeActivity =
  | "editing"
  | "running"
  | "reading"
  | "planning"
  | "delegating"
  | "waiting_permission"
  | "failed"
  | "idle";

export type OfficeAgentKind =
  | "claude_code"
  | "cursor"
  | "grok_build"
  | "opencode"
  | "copilot"
  | "antigravity"
  | "gemini"
  | "codex"
  | "other";

export type OfficeEventKind =
  | "session_started"
  | "session_ended"
  | "tool_started"
  | "tool_finished"
  | "permission_requested"
  | "permission_resolved"
  | "subagent_started"
  | "subagent_finished"
  | "message"
  | "error"
  | "note"
  | "unknown";

export type OfficeMessageKind = "order" | "question" | "delivery" | "notice";

export type OfficeAgentRef = {
  id: string;
  kind: OfficeAgentKind;
  name: string;
};

export type OfficeEvent = {
  id: string;
  time: string;
  agent: OfficeAgentRef;
  parent_agent?: string;
  kind: OfficeEventKind;
  tool?: string;
  activity: OfficeActivity;
  text: string;
  task?: string;
  branch?: string;
};

export type OfficeMessage = {
  id: string;
  time: string;
  from: string;
  to: string;
  kind: OfficeMessageKind;
  text: string;
  task?: string;
  reply_to?: string;
  criteria: string[];
};

export type OfficeStateGroup = "waiting" | "failed" | "active" | "idle";

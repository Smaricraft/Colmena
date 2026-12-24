//! `Event`: what an agent is doing (decision 0003).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CriterionId, EventId, MessageId, TaskId, Timestamp};
use crate::limits::{
    MAX_AGENT_ID, MAX_CRITERIA, MAX_EVENT_TEXT, MAX_LABEL, NO_CONTROL_PATTERN, TEXT_PATTERN,
};

/// What an agent is doing, as one wire document. Read it with
/// `parse_event`, which checks every limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "Event.ts")]
#[schemars(title = "Event")]
pub struct Event {
    /// Major version of the format, always `1` (`SCHEMA_VERSION`).
    #[schemars(range(min = 1, max = 1))]
    pub v: u32,
    /// Unique id of this event, a UUID v7.
    pub id: EventId,
    /// When it happened, in UTC.
    pub time: Timestamp,
    /// The agent that did it.
    pub agent: AgentRef,
    /// Id of the parent agent, set only for subagents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(length(min = 1, max = MAX_AGENT_ID), regex(pattern = NO_CONTROL_PATTERN))]
    pub parent_agent: Option<String>,
    /// Which adapter produced the event.
    pub source: EventSource,
    /// The vision's event "type".
    pub kind: EventKind,
    /// Tool or command name the adapter saw, for example `Edit` or `Bash`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(length(max = MAX_LABEL), regex(pattern = NO_CONTROL_PATTERN))]
    pub tool: Option<String>,
    /// What the agent is doing now; the 3D world maps it to a posture.
    pub activity: Activity,
    /// Short human summary, the floating card's "last action". Never file contents.
    #[schemars(length(max = MAX_EVENT_TEXT), regex(pattern = TEXT_PATTERN))]
    pub text: String,
    /// Task the agent is working on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<TaskId>,
    /// Git branch the agent is working on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(length(max = MAX_LABEL), regex(pattern = NO_CONTROL_PATTERN))]
    pub branch: Option<String>,
    /// Git worktree the agent is working in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(length(max = MAX_LABEL), regex(pattern = NO_CONTROL_PATTERN))]
    pub worktree: Option<String>,
    /// Acceptance criteria the event touches. Empty when absent.
    #[serde(default)]
    #[schemars(length(max = MAX_CRITERIA))]
    pub criteria: Vec<CriterionId>,
    /// Message this event is about, for `message` events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<MessageId>,
}

/// An agent, as named in events and messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "AgentRef.ts")]
pub struct AgentRef {
    /// Stable id of the agent in this Colmena session.
    #[schemars(length(min = 1, max = MAX_AGENT_ID), regex(pattern = NO_CONTROL_PATTERN))]
    pub id: String,
    /// Which tool the agent is.
    pub kind: AgentKind,
    /// Name shown in the UI.
    #[schemars(length(min = 1, max = MAX_AGENT_ID), regex(pattern = NO_CONTROL_PATTERN))]
    pub name: String,
}

/// Which tool an agent is. Open: unknown values read as `other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "AgentKind.ts")]
pub enum AgentKind {
    ClaudeCode,
    Cursor,
    GrokBuild,
    Opencode,
    Copilot,
    Antigravity,
    Gemini,
    Codex,
    /// Any other tool, including values added in a later minor version.
    #[serde(other)]
    Other,
}

/// Which adapter produced an event. Open: unknown values read as `unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "EventSource.ts")]
pub enum EventSource {
    /// A Claude Code hook (`colmena-hook`).
    Hook,
    /// An ACP adapter.
    Acp,
    /// The MCP switchboard (`colmena-mcp`).
    Mcp,
    /// The core itself.
    Core,
    /// The demo mode.
    Demo,
    /// Any other source, including values added in a later minor version.
    #[serde(other)]
    Unknown,
}

/// The vision's event "type". Open: unknown values read as `unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "EventKind.ts")]
pub enum EventKind {
    SessionStarted,
    SessionEnded,
    ToolStarted,
    ToolFinished,
    PermissionRequested,
    PermissionResolved,
    SubagentStarted,
    SubagentFinished,
    /// A message was sent or received; see `Event.message`.
    Message,
    Error,
    Note,
    /// Any other kind, including values added in a later minor version.
    #[serde(other)]
    Unknown,
}

/// What an agent is doing. Closed: a new value is a major change, because
/// each one maps to a posture in the 3D world (decision 0003).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "Activity.ts")]
pub enum Activity {
    /// Typing.
    Editing,
    /// Typing.
    Running,
    /// Magnifier.
    Reading,
    /// Whiteboard.
    Planning,
    /// Envelope.
    Delegating,
    /// Yellow question mark.
    WaitingPermission,
    /// Red cross.
    Failed,
    /// Kitchen or sofa.
    Idle,
}

impl Activity {
    /// Every value, in declaration order.
    pub const ALL: [Activity; 8] = [
        Activity::Editing,
        Activity::Running,
        Activity::Reading,
        Activity::Planning,
        Activity::Delegating,
        Activity::WaitingPermission,
        Activity::Failed,
        Activity::Idle,
    ];
}

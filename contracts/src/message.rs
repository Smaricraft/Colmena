//! `Message`: an order, question, delivery or notice between agents (decision 0003).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CriterionId, MessageId, TaskId, Timestamp};
use crate::limits::{
    MAX_AGENT_ID, MAX_CRITERIA, MAX_LABEL, MAX_MESSAGE_TEXT, NO_CONTROL_PATTERN, TEXT_PATTERN,
};

/// A message between two agents, as one wire document. Read it with
/// `parse_message`, which checks every limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "Message.ts")]
#[schemars(title = "Message")]
pub struct Message {
    /// Major version of the format, always `1` (`SCHEMA_VERSION`).
    #[schemars(range(min = 1, max = 1))]
    pub v: u32,
    /// Unique id of this message, a UUID v7.
    pub id: MessageId,
    /// When it was sent, in UTC.
    pub time: Timestamp,
    /// Id of the sending agent.
    #[schemars(length(min = 1, max = MAX_AGENT_ID), regex(pattern = NO_CONTROL_PATTERN))]
    pub from: String,
    /// Id of the receiving agent.
    #[schemars(length(min = 1, max = MAX_AGENT_ID), regex(pattern = NO_CONTROL_PATTERN))]
    pub to: String,
    /// What kind of message it is.
    pub kind: MessageKind,
    /// The message itself.
    #[schemars(length(max = MAX_MESSAGE_TEXT), regex(pattern = TEXT_PATTERN))]
    pub text: String,
    /// Task the message is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<TaskId>,
    /// Git branch the message is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(length(max = MAX_LABEL), regex(pattern = NO_CONTROL_PATTERN))]
    pub branch: Option<String>,
    /// Acceptance criteria the message affects. Empty when absent.
    #[serde(default)]
    #[schemars(length(max = MAX_CRITERIA))]
    pub criteria: Vec<CriterionId>,
    /// The message this one answers, for example the order a delivery completes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reply_to: Option<MessageId>,
}

/// What kind of message it is. Closed: a new value is a major change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "MessageKind.ts")]
pub enum MessageKind {
    /// Work for the receiver to do.
    Order,
    /// A question the receiver should answer.
    Question,
    /// The result of an order.
    Delivery,
    /// Information that needs no answer.
    Notice,
}

impl MessageKind {
    /// Every value, in declaration order.
    pub const ALL: [MessageKind; 4] = [
        MessageKind::Order,
        MessageKind::Question,
        MessageKind::Delivery,
        MessageKind::Notice,
    ];
}

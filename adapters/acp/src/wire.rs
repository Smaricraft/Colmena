//! JSON-RPC 2.0 and the ACP v1 subset used by spec 006 (C-67).
//!
//! Unknown fields are ignored. Unknown enum values become `Unknown`, except
//! a tool kind, which becomes `other`. Agent request ids may be a number or a
//! string and are echoed back unchanged.

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// JSON-RPC request id: a number or a string, kept exactly as received.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RpcId {
    /// Integer id. Fractional numbers are rejected.
    Number(i64),
    /// String id.
    String(String),
}

impl Serialize for RpcId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Number(n) => serializer.serialize_i64(*n),
            Self::String(s) => serializer.serialize_str(s),
        }
    }
}

impl<'de> Deserialize<'de> for RpcId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct IdVisitor;
        impl Visitor<'_> for IdVisitor {
            type Value = RpcId;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON-RPC id that is a number or a string")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<RpcId, E> {
                Ok(RpcId::Number(v))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<RpcId, E> {
                i64::try_from(v)
                    .map(RpcId::Number)
                    .map_err(|_| E::custom("JSON-RPC id is out of range"))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<RpcId, E> {
                Ok(RpcId::String(v.to_owned()))
            }
            fn visit_string<E: de::Error>(self, v: String) -> Result<RpcId, E> {
                Ok(RpcId::String(v))
            }
        }
        deserializer.deserialize_any(IdVisitor)
    }
}

/// JSON-RPC error object. The `message` and `data` stay on the wire type and
/// never go into contract events (C-72).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcError {
    /// Error code.
    pub code: i64,
    /// Short description from the peer.
    #[serde(default)]
    pub message: String,
    /// Optional extra data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// A parsed JSON-RPC message.
#[derive(Debug, Clone, PartialEq)]
pub enum RpcMessage {
    /// Request that expects a response.
    Request {
        /// Request id.
        id: RpcId,
        /// Method name.
        method: String,
        /// Parameters, or `null` when omitted.
        params: Value,
    },
    /// Notification with no id.
    Notification {
        /// Method name.
        method: String,
        /// Parameters, or `null` when omitted.
        params: Value,
    },
    /// Response to an earlier request.
    Response {
        /// Echoed request id.
        id: RpcId,
        /// `Ok` for `result`, `Err` for `error`.
        outcome: Result<Value, RpcError>,
    },
}

/// Why a line is not valid JSON-RPC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpcParseError {
    /// The line is not JSON.
    InvalidJson,
    /// JSON, but not a JSON-RPC 2.0 object (including a batch array).
    InvalidRpc,
    /// A response with no `id`.
    ResponseWithoutId,
}

/// Parses one JSON-RPC line.
pub fn parse_rpc_line(line: &str) -> Result<RpcMessage, RpcParseError> {
    let value: Value = serde_json::from_str(line).map_err(|_| RpcParseError::InvalidJson)?;
    parse_rpc_value(value)
}

/// Parses one JSON-RPC value.
pub fn parse_rpc_value(value: Value) -> Result<RpcMessage, RpcParseError> {
    if value.is_array() {
        return Err(RpcParseError::InvalidRpc);
    }
    let obj = value.as_object().ok_or(RpcParseError::InvalidRpc)?;
    match obj.get("jsonrpc").and_then(Value::as_str) {
        Some("2.0") => {}
        _ => return Err(RpcParseError::InvalidRpc),
    }

    let method = obj.get("method").and_then(Value::as_str).map(str::to_owned);
    let has_result = obj.contains_key("result");
    let has_error = obj.contains_key("error");
    let id = match obj.get("id") {
        None | Some(Value::Null) => None,
        Some(v) => Some(RpcId::deserialize(v).map_err(|_| RpcParseError::InvalidRpc)?),
    };

    if let Some(method) = method {
        if has_result || has_error {
            return Err(RpcParseError::InvalidRpc);
        }
        let params = obj.get("params").cloned().unwrap_or(Value::Null);
        return match id {
            Some(id) => Ok(RpcMessage::Request { id, method, params }),
            None => Ok(RpcMessage::Notification { method, params }),
        };
    }

    if has_result == has_error {
        return Err(RpcParseError::InvalidRpc);
    }
    let Some(id) = id else {
        return Err(RpcParseError::ResponseWithoutId);
    };
    if has_error {
        let error = obj
            .get("error")
            .ok_or(RpcParseError::InvalidRpc)
            .and_then(|v| RpcError::deserialize(v).map_err(|_| RpcParseError::InvalidRpc))?;
        Ok(RpcMessage::Response {
            id,
            outcome: Err(error),
        })
    } else {
        Ok(RpcMessage::Response {
            id,
            outcome: Ok(obj.get("result").cloned().unwrap_or(Value::Null)),
        })
    }
}

/// Builds a JSON-RPC request object.
pub fn request_value(id: i64, method: &str, params: Value) -> Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    })
}

/// Builds a JSON-RPC notification object.
pub fn notification_value(method: &str, params: Value) -> Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "method": method,
        "params": params,
    })
}

/// Builds a JSON-RPC success response, echoing `id` unchanged.
pub fn result_value(id: &RpcId, result: Value) -> Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

/// Builds a JSON-RPC error response, echoing `id` unchanged.
pub fn error_value(id: &RpcId, code: i64, message: &str) -> Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
}

/// Why a prompt turn stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// The model finished without requesting more tools.
    EndTurn,
    /// The token limit was reached.
    MaxTokens,
    /// The turn hit the maximum number of model requests.
    MaxTurnRequests,
    /// The agent refused to continue.
    Refusal,
    /// The client cancelled the turn.
    Cancelled,
    /// Any other value.
    #[serde(other)]
    Unknown,
}

/// Coarse tool category. Unknown values become `other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// Reading files or data.
    Read,
    /// Modifying files or content.
    Edit,
    /// Removing files or data.
    Delete,
    /// Moving or renaming files.
    Move,
    /// Searching for information.
    Search,
    /// Running commands or code.
    Execute,
    /// Internal reasoning or planning.
    Think,
    /// Retrieving external data.
    Fetch,
    /// Switching the session mode.
    SwitchMode,
    /// Other tool types, including unknown values.
    #[default]
    #[serde(other)]
    Other,
}

/// Tool call status. Unknown values become `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCallStatus {
    /// Not started.
    Pending,
    /// Currently running.
    InProgress,
    /// Finished successfully.
    Completed,
    /// Finished with an error.
    Failed,
    /// Any other value.
    #[serde(other)]
    Unknown,
}

/// Hint on a permission option. A string that is not a known value is `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionOptionKind {
    /// Allow this operation only this time.
    AllowOnce,
    /// Allow this operation and remember the choice.
    AllowAlways,
    /// Reject this operation only this time.
    RejectOnce,
    /// Reject this operation and remember the choice.
    RejectAlways,
    /// Any other string.
    #[serde(other)]
    Unknown,
}

/// Content of a message chunk or tool output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    /// Plain text.
    Text {
        /// The text.
        text: String,
    },
    /// Image payload. Fields other than `type` are kept only as needed to parse.
    Image {
        /// Optional MIME type.
        #[serde(default)]
        mime_type: Option<String>,
    },
    /// Audio payload.
    Audio {
        /// Optional MIME type.
        #[serde(default)]
        mime_type: Option<String>,
    },
    /// Embedded resource.
    Resource {
        /// Resource body, ignored except for parsing.
        #[serde(default)]
        resource: Value,
    },
    /// Link to a resource.
    ResourceLink {
        /// Resource URI.
        #[serde(default)]
        uri: Option<String>,
    },
    /// Any other content type.
    #[serde(other)]
    Unknown,
}

/// File location attached to a tool call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallLocation {
    /// Absolute path as sent by the agent.
    pub path: String,
    /// Optional 1-based line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One entry of a `plan` update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanEntry {
    /// Entry text.
    #[serde(default)]
    pub content: String,
    /// Priority, if the agent sent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    /// Status, if the agent sent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// Payload of a `session/update` notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "sessionUpdate", rename_all = "snake_case")]
pub enum SessionUpdate {
    /// Streamed user message chunk.
    UserMessageChunk {
        /// Chunk content.
        content: ContentBlock,
        /// Optional message id.
        #[serde(default, rename = "messageId", skip_serializing_if = "Option::is_none")]
        message_id: Option<String>,
    },
    /// Streamed agent message chunk.
    AgentMessageChunk {
        /// Chunk content.
        content: ContentBlock,
        /// Optional message id.
        #[serde(default, rename = "messageId", skip_serializing_if = "Option::is_none")]
        message_id: Option<String>,
    },
    /// Streamed agent thought chunk.
    AgentThoughtChunk {
        /// Chunk content.
        content: ContentBlock,
        /// Optional message id.
        #[serde(default, rename = "messageId", skip_serializing_if = "Option::is_none")]
        message_id: Option<String>,
    },
    /// A new tool call.
    ToolCall {
        /// Tool call id.
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        /// Human-readable title.
        #[serde(default)]
        title: String,
        /// Optional programmatic name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Tool kind.
        #[serde(default)]
        kind: ToolKind,
        /// Status.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<ToolCallStatus>,
        /// Locations.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        locations: Vec<ToolCallLocation>,
        /// Content produced so far.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content: Option<Value>,
        /// Raw input.
        #[serde(default, rename = "rawInput", skip_serializing_if = "Option::is_none")]
        raw_input: Option<Value>,
        /// Raw output.
        #[serde(default, rename = "rawOutput", skip_serializing_if = "Option::is_none")]
        raw_output: Option<Value>,
    },
    /// A change to a tool call.
    ToolCallUpdate {
        /// Tool call id.
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        /// Human-readable title.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// Optional programmatic name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Tool kind.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<ToolKind>,
        /// Status.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<ToolCallStatus>,
        /// Locations.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        locations: Option<Vec<ToolCallLocation>>,
        /// Content produced so far.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content: Option<Value>,
        /// Raw input.
        #[serde(default, rename = "rawInput", skip_serializing_if = "Option::is_none")]
        raw_input: Option<Value>,
        /// Raw output.
        #[serde(default, rename = "rawOutput", skip_serializing_if = "Option::is_none")]
        raw_output: Option<Value>,
    },
    /// The agent's execution plan.
    Plan {
        /// Plan entries.
        #[serde(default)]
        entries: Vec<PlanEntry>,
    },
    /// Current session mode changed.
    CurrentModeUpdate {
        /// Mode id.
        #[serde(default, rename = "currentModeId")]
        current_mode_id: String,
    },
    /// Slash commands changed.
    AvailableCommandsUpdate {
        /// Commands, kept as JSON for T2 to ignore.
        #[serde(default, rename = "availableCommands")]
        available_commands: Value,
    },
    /// Context window usage.
    UsageUpdate {
        /// Tokens used.
        #[serde(default)]
        used: u64,
        /// Window size.
        #[serde(default)]
        size: u64,
    },
    /// Session metadata changed.
    SessionInfoUpdate {
        /// Title, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    /// Configuration options changed.
    ConfigOptionUpdate {
        /// Options, kept as JSON for T2 to ignore.
        #[serde(default, rename = "configOptions")]
        config_options: Value,
    },
    /// Any other `sessionUpdate` value.
    #[serde(other)]
    Unknown,
}

/// `session/update` notification params.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionNotification {
    /// Agent session id.
    #[serde(rename = "sessionId")]
    pub session_id: String,
    /// Update payload.
    pub update: SessionUpdate,
}

/// One option on a permission request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WirePermissionOption {
    /// Option id.
    #[serde(rename = "optionId")]
    pub option_id: String,
    /// Display name.
    pub name: String,
    /// Kind hint. Must be a string on the wire.
    pub kind: PermissionOptionKind,
}

/// Tool call excerpt inside a permission request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PermissionToolCall {
    /// Tool call id.
    #[serde(rename = "toolCallId")]
    pub tool_call_id: String,
    /// Title, if present.
    #[serde(default)]
    pub title: String,
    /// Kind, defaulting to `other`.
    #[serde(default)]
    pub kind: ToolKind,
}

/// `session/request_permission` params.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestPermissionParams {
    /// Agent session id.
    #[serde(rename = "sessionId")]
    pub session_id: String,
    /// Tool call that needs permission.
    #[serde(rename = "toolCall")]
    pub tool_call: PermissionToolCall,
    /// Options offered to the user.
    pub options: Vec<WirePermissionOption>,
}

/// Result of `initialize`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct InitializeResult {
    /// Protocol version chosen by the agent.
    #[serde(rename = "protocolVersion")]
    pub protocol_version: u16,
}

/// Result of `session/new`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NewSessionResult {
    /// Agent session id.
    #[serde(rename = "sessionId")]
    pub session_id: String,
}

/// Result of `session/prompt`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PromptResult {
    /// Why the turn stopped.
    #[serde(rename = "stopReason")]
    pub stop_reason: StopReason,
}

/// ACP protocol version spoken by this client.
pub const PROTOCOL_VERSION: u16 = 1;

/// JSON-RPC method not found.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// JSON-RPC invalid params.
pub const INVALID_PARAMS: i64 = -32602;
/// ACP authentication required.
pub const AUTH_REQUIRED: i64 = -32000;

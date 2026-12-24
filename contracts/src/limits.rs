//! Limits of the v1 wire format (spec 002, C-16).
//!
//! [`crate::validate`] enforces them, and the same constants feed the
//! `schemars` attributes, so the JSON Schema states the same limits.
//! Lengths count Unicode scalar values, like JSON Schema's `maxLength`.

/// Largest accepted document, in bytes, checked before any parsing.
pub const MAX_DOCUMENT_BYTES: usize = 64 * 1024;
/// Longest `Event.text`.
pub const MAX_EVENT_TEXT: usize = 500;
/// Longest `Message.text`.
pub const MAX_MESSAGE_TEXT: usize = 4000;
/// Most `criteria` in one document.
pub const MAX_CRITERIA: usize = 50;
/// Longest agent id (`agent.id`, `parent_agent`, `from`, `to`), agent name or task id.
pub const MAX_AGENT_ID: usize = 200;
/// Longest `branch`, `worktree` or `tool`.
pub const MAX_LABEL: usize = 255;

/// Free text (`text`): no control characters (Unicode category `Cc`) other
/// than `\t` and `\n`.
pub const TEXT_PATTERN: &str = r"^[^\u0000-\u0008\u000B-\u001F\u007F-\u009F]*$";
/// Ids, names, `branch`, `worktree` and `tool`: no control characters at all.
pub const NO_CONTROL_PATTERN: &str = r"^[^\u0000-\u001F\u007F-\u009F]*$";
/// A criterion id: `C-` and 2 to 4 ASCII digits.
pub const CRITERION_ID_PATTERN: &str = r"^C-[0-9]{2,4}$";
/// A lowercase, hyphenated UUID with version 7 and the RFC 9562 variant.
pub const UUID_V7_PATTERN: &str =
    r"^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$";
/// `YYYY-MM-DDTHH:MM:SS.mmmZ`. The schema cannot check that the day exists in
/// its month; [`crate::validate`] does.
pub const TIMESTAMP_PATTERN: &str = r"^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]\.[0-9]{3}Z$";

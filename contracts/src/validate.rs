//! Validated parsing of events and messages (spec 002, C-16 and C-17).
//!
//! [`parse_event`] and [`parse_message`] are the only way the core, the
//! adapters and the switchboard read these documents. They:
//!
//! 1. reject input larger than [`MAX_DOCUMENT_BYTES`] before parsing;
//! 2. read only `v`, and reject any major version but [`SCHEMA_VERSION`];
//! 3. deserialize, ignoring unknown fields (decision 0003);
//! 4. check every field rule, returning the first broken one.

use std::fmt;

use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::limits::{
    MAX_AGENT_ID, MAX_CRITERIA, MAX_DOCUMENT_BYTES, MAX_EVENT_TEXT, MAX_LABEL, MAX_MESSAGE_TEXT,
};
use crate::{Event, Message, SCHEMA_VERSION};

/// Why a document was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContractError {
    /// The input is larger than [`MAX_DOCUMENT_BYTES`]; it was not parsed.
    TooLarge { len: usize, max: usize },
    /// `v` is missing or is not [`SCHEMA_VERSION`]. `found` is the JSON text
    /// of `v` (shortened and escaped), or `None` when it is missing.
    Version {
        found: Option<String>,
        expected: u32,
    },
    /// Not JSON, or not the shape of the type. The message is from
    /// `serde_json`, shortened and with control characters escaped.
    Malformed(String),
    /// A field breaks a rule. `field` is a path such as `agent.id` or `criteria[2]`.
    Invalid { field: String, rule: Rule },
}

/// A field rule of spec 002, C-16.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Rule {
    /// Must not be empty.
    Empty,
    /// Longer than `max` Unicode scalar values.
    TooLong { max: usize },
    /// Has a control character: any in an id, name, `branch`, `worktree` or
    /// `tool`, any but `\n` and `\t` in `text`.
    ControlCharacter,
    /// More than `max` items.
    TooManyItems { max: usize },
    /// Not `C-` and 2 to 4 ASCII digits.
    BadCriterionId,
    /// Not a lowercase, hyphenated UUID with version 7.
    NotUuidV7,
    /// Not `YYYY-MM-DDTHH:MM:SS.mmmZ`, or not a real date and time.
    BadTimestamp,
}

impl ContractError {
    /// Short, stable code of the error, used to name the invalid fixtures.
    pub fn code(&self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::Version { .. } => "version",
            Self::Malformed(_) => "malformed",
            Self::Invalid { rule, .. } => rule.code(),
        }
    }

    fn invalid(field: impl Into<String>, rule: Rule) -> Self {
        Self::Invalid {
            field: field.into(),
            rule,
        }
    }
}

impl Rule {
    /// Short, stable code of the rule.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong { .. } => "too_long",
            Self::ControlCharacter => "control_character",
            Self::TooManyItems { .. } => "too_many_items",
            Self::BadCriterionId => "bad_criterion_id",
            Self::NotUuidV7 => "not_uuid_v7",
            Self::BadTimestamp => "bad_timestamp",
        }
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("must not be empty"),
            Self::TooLong { max } => write!(f, "is longer than {max} characters"),
            Self::ControlCharacter => f.write_str("has a control character that is not allowed"),
            Self::TooManyItems { max } => write!(f, "has more than {max} items"),
            Self::BadCriterionId => f.write_str("is not `C-` and 2 to 4 digits"),
            Self::NotUuidV7 => f.write_str("is not a lowercase hyphenated UUID v7"),
            Self::BadTimestamp => {
                f.write_str("is not a real UTC time in the form YYYY-MM-DDTHH:MM:SS.mmmZ")
            }
        }
    }
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len, max } => {
                write!(f, "document is {len} bytes, more than the {max} allowed")
            }
            Self::Version {
                found: Some(v),
                expected,
            } => write!(f, "unsupported version `v` {v}, expected {expected}"),
            Self::Version {
                found: None,
                expected,
            } => write!(f, "missing version `v`, expected {expected}"),
            Self::Malformed(msg) => write!(f, "malformed document: {msg}"),
            Self::Invalid { field, rule } => write!(f, "`{field}` {rule}"),
        }
    }
}

impl std::error::Error for ContractError {}

/// Parses and validates one event.
pub fn parse_event(input: &str) -> Result<Event, ContractError> {
    let event: Event = parse_versioned(input)?;
    validate_event(&event)?;
    Ok(event)
}

/// Parses and validates one message.
pub fn parse_message(input: &str) -> Result<Message, ContractError> {
    let message: Message = parse_versioned(input)?;
    validate_message(&message)?;
    Ok(message)
}

/// Only `v`; every other field is skipped without being checked.
#[derive(Deserialize)]
struct VersionProbe {
    #[serde(default)]
    v: Option<serde_json::Value>,
}

fn parse_versioned<T: DeserializeOwned>(input: &str) -> Result<T, ContractError> {
    if input.len() > MAX_DOCUMENT_BYTES {
        return Err(ContractError::TooLarge {
            len: input.len(),
            max: MAX_DOCUMENT_BYTES,
        });
    }
    let probe: VersionProbe = serde_json::from_str(input).map_err(malformed)?;
    match probe.v {
        Some(serde_json::Value::Number(n)) if n.as_u64() == Some(u64::from(SCHEMA_VERSION)) => {}
        found => {
            return Err(ContractError::Version {
                found: found.map(|v| sanitize(&v.to_string())),
                expected: SCHEMA_VERSION,
            })
        }
    }
    serde_json::from_str(input).map_err(malformed)
}

fn malformed(err: serde_json::Error) -> ContractError {
    ContractError::Malformed(sanitize(&err.to_string()))
}

/// Escapes control characters and shortens `s`, so input echoed in an
/// error message cannot carry terminal escapes into logs or the UI.
fn sanitize(s: &str) -> String {
    const MAX: usize = 200;
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i == MAX {
            out.push('…');
            break;
        }
        if c.is_control() {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

/// Checks every rule of spec 002, C-16, on an event that is already built,
/// for example by an adapter or the demo mode. [`parse_event`] calls it too,
/// so both accept and reject exactly the same events. It also checks that `v`
/// is [`SCHEMA_VERSION`], but not the size limit, which applies to JSON text.
pub fn validate_event(e: &Event) -> Result<(), ContractError> {
    version(e.v)?;
    field("id", uuid_v7(e.id.as_str()))?;
    field("time", timestamp(e.time.as_str()))?;
    field("agent.id", id_string(&e.agent.id, MAX_AGENT_ID))?;
    field("agent.name", id_string(&e.agent.name, MAX_AGENT_ID))?;
    if let Some(p) = &e.parent_agent {
        field("parent_agent", id_string(p, MAX_AGENT_ID))?;
    }
    if let Some(t) = &e.tool {
        field("tool", label(t))?;
    }
    field("text", text(&e.text, MAX_EVENT_TEXT))?;
    if let Some(t) = &e.task {
        field("task", id_string(t.as_str(), MAX_AGENT_ID))?;
    }
    if let Some(b) = &e.branch {
        field("branch", label(b))?;
    }
    if let Some(w) = &e.worktree {
        field("worktree", label(w))?;
    }
    criteria(&e.criteria)?;
    if let Some(m) = &e.message {
        field("message", uuid_v7(m.as_str()))?;
    }
    Ok(())
}

/// Checks every rule of spec 002, C-16, on a message that is already built.
/// [`parse_message`] calls it too. Like [`validate_event`], it checks `v` but
/// not the size limit.
pub fn validate_message(m: &Message) -> Result<(), ContractError> {
    version(m.v)?;
    field("id", uuid_v7(m.id.as_str()))?;
    field("time", timestamp(m.time.as_str()))?;
    field("from", id_string(&m.from, MAX_AGENT_ID))?;
    field("to", id_string(&m.to, MAX_AGENT_ID))?;
    field("text", text(&m.text, MAX_MESSAGE_TEXT))?;
    if let Some(t) = &m.task {
        field("task", id_string(t.as_str(), MAX_AGENT_ID))?;
    }
    if let Some(b) = &m.branch {
        field("branch", label(b))?;
    }
    criteria(&m.criteria)?;
    if let Some(r) = &m.reply_to {
        field("reply_to", uuid_v7(r.as_str()))?;
    }
    Ok(())
}

fn version(v: u32) -> Result<(), ContractError> {
    if v == SCHEMA_VERSION {
        Ok(())
    } else {
        Err(ContractError::Version {
            found: Some(v.to_string()),
            expected: SCHEMA_VERSION,
        })
    }
}

fn field(name: &str, result: Result<(), Rule>) -> Result<(), ContractError> {
    result.map_err(|rule| ContractError::invalid(name, rule))
}

fn criteria(items: &[crate::CriterionId]) -> Result<(), ContractError> {
    if items.len() > MAX_CRITERIA {
        return Err(ContractError::invalid(
            "criteria",
            Rule::TooManyItems { max: MAX_CRITERIA },
        ));
    }
    for (i, c) in items.iter().enumerate() {
        field(&format!("criteria[{i}]"), criterion_id(c.as_str()))?;
    }
    Ok(())
}

fn check_chars(s: &str, allowed: fn(char) -> bool) -> Result<(), Rule> {
    if s.chars().any(|c| c.is_control() && !allowed(c)) {
        Err(Rule::ControlCharacter)
    } else {
        Ok(())
    }
}

fn max_len(s: &str, max: usize) -> Result<(), Rule> {
    if s.chars().count() > max {
        Err(Rule::TooLong { max })
    } else {
        Ok(())
    }
}

/// Free text: at most `max` characters, no control characters but `\n` and `\t`.
pub(crate) fn text(s: &str, max: usize) -> Result<(), Rule> {
    max_len(s, max)?;
    check_chars(s, |c| c == '\n' || c == '\t')
}

/// An agent id, agent name or task id: 1 to `max` characters, no control
/// characters at all.
pub(crate) fn id_string(s: &str, max: usize) -> Result<(), Rule> {
    if s.is_empty() {
        return Err(Rule::Empty);
    }
    max_len(s, max)?;
    check_chars(s, |_| false)
}

/// `branch`, `worktree` or `tool`: at most [`MAX_LABEL`] characters, no
/// control characters at all.
pub(crate) fn label(s: &str) -> Result<(), Rule> {
    max_len(s, MAX_LABEL)?;
    check_chars(s, |_| false)
}

/// `C-` and 2 to 4 ASCII digits.
pub(crate) fn criterion_id(s: &str) -> Result<(), Rule> {
    match s.strip_prefix("C-") {
        Some(d) if (2..=4).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()) => Ok(()),
        _ => Err(Rule::BadCriterionId),
    }
}

/// A lowercase, hyphenated UUID with version 7 and the RFC 9562 variant.
pub(crate) fn uuid_v7(s: &str) -> Result<(), Rule> {
    // `try_parse` also accepts braced, URN and unhyphenated forms; comparing
    // with the canonical rendering rejects them and any uppercase digit.
    match uuid::Uuid::try_parse(s) {
        Ok(u)
            if u.get_version_num() == 7
                && u.get_variant() == uuid::Variant::RFC4122
                && u.hyphenated().to_string() == s =>
        {
            Ok(())
        }
        _ => Err(Rule::NotUuidV7),
    }
}

/// Exactly `YYYY-MM-DDTHH:MM:SS.mmmZ`, and a real date and time.
pub(crate) fn timestamp(s: &str) -> Result<(), Rule> {
    let b = s.as_bytes();
    let shape_ok = b.len() == 24
        && b.iter().enumerate().all(|(i, &c)| match i {
            4 | 7 => c == b'-',
            10 => c == b'T',
            13 | 16 => c == b':',
            19 => c == b'.',
            23 => c == b'Z',
            _ => c.is_ascii_digit(),
        });
    if !shape_ok {
        return Err(Rule::BadTimestamp);
    }
    let num = |from: usize, to: usize| -> u32 {
        b[from..to]
            .iter()
            .fold(0, |acc, &c| acc * 10 + u32::from(c - b'0'))
    };
    let (year, month, day) = (num(0, 4), num(5, 7), num(8, 10));
    let (hour, minute, second) = (num(11, 13), num(14, 16), num(17, 19));
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(Rule::BadTimestamp),
    };
    if day == 0 || day > days_in_month || hour > 23 || minute > 59 || second > 59 {
        return Err(Rule::BadTimestamp);
    }
    Ok(())
}

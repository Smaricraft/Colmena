//! Identifiers and timestamps of the v1 wire format.
//!
//! They are plain strings on the wire and in TypeScript. Deserializing does
//! not check them: `parse_event` and `parse_message` do, and
//! so do the `parse` constructors here.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::limits::{
    CRITERION_ID_PATTERN, MAX_AGENT_ID, NO_CONTROL_PATTERN, TIMESTAMP_PATTERN, UUID_V7_PATTERN,
};
use crate::validate::{self, Rule};

macro_rules! string_newtype {
    ($name:ident) => {
        impl $name {
            /// The id as it appears on the wire.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }
    };
}

/// Id of an `Event`: a lowercase, hyphenated UUID v7.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
#[ts(export_to = "EventId.ts")]
pub struct EventId(#[schemars(regex(pattern = UUID_V7_PATTERN))] String);
string_newtype!(EventId);

impl EventId {
    /// A new random UUID v7 for the current time.
    pub fn new() -> Self {
        Self(uuid::Uuid::now_v7().hyphenated().to_string())
    }

    /// Checks that `s` is a lowercase, hyphenated UUID v7.
    pub fn parse(s: &str) -> Result<Self, Rule> {
        validate::uuid_v7(s).map(|()| Self(s.to_owned()))
    }
}

impl Default for EventId {
    fn default() -> Self {
        Self::new()
    }
}

/// Id of a `Message`: a lowercase, hyphenated UUID v7.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
#[ts(export_to = "MessageId.ts")]
pub struct MessageId(#[schemars(regex(pattern = UUID_V7_PATTERN))] String);
string_newtype!(MessageId);

impl MessageId {
    /// A new random UUID v7 for the current time.
    pub fn new() -> Self {
        Self(uuid::Uuid::now_v7().hyphenated().to_string())
    }

    /// Checks that `s` is a lowercase, hyphenated UUID v7.
    pub fn parse(s: &str) -> Result<Self, Rule> {
        validate::uuid_v7(s).map(|()| Self(s.to_owned()))
    }
}

impl Default for MessageId {
    fn default() -> Self {
        Self::new()
    }
}

/// Id of a task, for example `002-T1` or a GitHub issue number. 1 to 200
/// characters, no control characters.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
#[ts(export_to = "TaskId.ts")]
pub struct TaskId(
    #[schemars(length(min = 1, max = MAX_AGENT_ID), regex(pattern = NO_CONTROL_PATTERN))] String,
);
string_newtype!(TaskId);

impl TaskId {
    /// Checks the length and the characters of `s`.
    pub fn parse(s: &str) -> Result<Self, Rule> {
        validate::id_string(s, MAX_AGENT_ID).map(|()| Self(s.to_owned()))
    }
}

/// Id of an acceptance criterion: `C-` and 2 to 4 ASCII digits, for example `C-14`.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
#[ts(export_to = "CriterionId.ts")]
pub struct CriterionId(#[schemars(regex(pattern = CRITERION_ID_PATTERN))] String);
string_newtype!(CriterionId);

impl CriterionId {
    /// Checks that `s` is `C-` and 2 to 4 ASCII digits.
    pub fn parse(s: &str) -> Result<Self, Rule> {
        validate::criterion_id(s).map(|()| Self(s.to_owned()))
    }
}

/// A UTC time, always `YYYY-MM-DDTHH:MM:SS.mmmZ`, so timestamps sort as text.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
#[ts(export_to = "Timestamp.ts")]
pub struct Timestamp(#[schemars(regex(pattern = TIMESTAMP_PATTERN))] String);
string_newtype!(Timestamp);

impl Timestamp {
    /// Checks the exact form of `s` and that it is a real date and time.
    pub fn parse(s: &str) -> Result<Self, Rule> {
        validate::timestamp(s).map(|()| Self(s.to_owned()))
    }

    /// The current time, truncated to milliseconds.
    pub fn now() -> Self {
        let millis = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
            Err(e) => -i64::try_from(e.duration().as_millis()).unwrap_or(i64::MAX),
        };
        Self::from_unix_millis(millis).unwrap_or_else(|| Self("1970-01-01T00:00:00.000Z".into()))
    }

    /// The time `millis` milliseconds after the Unix epoch, or `None` if its
    /// year is outside 0000 to 9999.
    pub fn from_unix_millis(millis: i64) -> Option<Self> {
        let days = millis.div_euclid(86_400_000);
        let ms_of_day = millis.rem_euclid(86_400_000);
        let (year, month, day) = civil_from_days(days);
        if !(0..=9999).contains(&year) {
            return None;
        }
        let (h, rest) = (ms_of_day / 3_600_000, ms_of_day % 3_600_000);
        let (m, rest) = (rest / 60_000, rest % 60_000);
        let (s, ms) = (rest / 1000, rest % 1000);
        Some(Self(format!(
            "{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{ms:03}Z"
        )))
    }
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c14_new_ids_are_valid() {
        assert!(EventId::parse(EventId::new().as_str()).is_ok());
        assert!(MessageId::parse(MessageId::new().as_str()).is_ok());
        assert!(Timestamp::parse(Timestamp::now().as_str()).is_ok());
    }

    #[test]
    fn c14_timestamp_from_unix_millis() {
        let t = |ms| Timestamp::from_unix_millis(ms).map(|t| t.0);
        assert_eq!(t(0).as_deref(), Some("1970-01-01T00:00:00.000Z"));
        assert_eq!(t(-1).as_deref(), Some("1969-12-31T23:59:59.999Z"));
        assert_eq!(
            t(951_782_400_123).as_deref(),
            Some("2000-02-29T00:00:00.123Z")
        );
        assert_eq!(
            t(1_798_502_400_000).as_deref(),
            Some("2026-12-29T00:00:00.000Z")
        );
        assert_eq!(t(i64::MAX), None);
    }
}

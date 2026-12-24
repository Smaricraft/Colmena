//! Shared types for Colmena.
//!
//! These Rust types are the single source of truth (decision 0002). The
//! TypeScript in `contracts/generated/ts/` is generated from them with `ts-rs`,
//! and the JSON Schema in `contracts/schema/` with `schemars`. Neither is ever
//! edited by hand. See `contracts/README.md` for the regenerate command.
//!
//! The wire format of [`Event`] and [`Message`] is decision 0003. Read them
//! with [`parse_event`] and [`parse_message`], which also check every limit
//! in [`limits`]. Values built in Rust are checked with [`validate_event`]
//! and [`validate_message`]. The core's bus carries them as [`BusItem`] and
//! hands them to subscribers as [`BusFrame`] (spec 003).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod bus;
pub mod event;
pub mod ids;
pub mod limits;
pub mod message;
pub mod ts_export;
pub mod validate;

pub use bus::{BusFrame, BusItem};
pub use event::{Activity, AgentKind, AgentRef, Event, EventKind, EventSource};
pub use ids::{CriterionId, EventId, MessageId, TaskId, Timestamp};
pub use message::{Message, MessageKind};
pub use validate::{
    parse_event, parse_message, validate_event, validate_message, ContractError, Rule,
};

/// Major version of the event and message format. Documents with any other
/// `v` are rejected (decision 0003).
pub const SCHEMA_VERSION: u32 = 1;

/// Name and version of the running Colmena app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "AppInfo.ts")]
pub struct AppInfo {
    /// Product name, always `"Colmena"`.
    pub name: String,
    /// Workspace version, for example `"0.1.0"`.
    pub version: String,
}

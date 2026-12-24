//! What travels on the core's event bus (spec 003, C-23).
//!
//! [`BusItem`] is what can be published: one [`Event`] or one [`Message`].
//! [`BusFrame`] is what a subscriber receives on the wire, for example over
//! the Tauri channel to the UI: an item, a notice that items were dropped
//! because the subscriber was too slow, or the end of the history snapshot.
//!
//! Both are adjacently tagged, so TypeScript sees discriminated unions:
//!
//! ```json
//! { "type": "item", "data": { "type": "event", "data": { "v": 1, "...": "..." } } }
//! { "type": "lagged", "data": { "missed": 12 } }
//! { "type": "snapshot_end" }
//! ```

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::validate::{validate_event, validate_message, ContractError};
use crate::{Event, Message};

/// One item that can be published on the bus.
///
/// Deserializing a `BusItem` does not check the limits of decision 0003. Call
/// [`BusItem::validate`] (the core's `EventBus::publish` always does).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export_to = "BusItem.ts")]
#[schemars(title = "BusItem")]
pub enum BusItem {
    /// What an agent is doing.
    Event(Event),
    /// A message between two agents.
    Message(Message),
}

impl BusItem {
    /// Checks every rule of spec 002, C-16, with [`validate_event`] or
    /// [`validate_message`].
    pub fn validate(&self) -> Result<(), ContractError> {
        match self {
            Self::Event(e) => validate_event(e),
            Self::Message(m) => validate_message(m),
        }
    }
}

impl From<Event> for BusItem {
    fn from(e: Event) -> Self {
        Self::Event(e)
    }
}

impl From<Message> for BusItem {
    fn from(m: Message) -> Self {
        Self::Message(m)
    }
}

/// One frame a bus subscriber receives.
///
/// A subscriber first gets its history snapshot as `Item` frames, then one
/// `SnapshotEnd`, then the live items. `Lagged` comes right before the next
/// item when the subscriber's queue overflowed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export_to = "BusFrame.ts")]
#[schemars(title = "BusFrame")]
// Frames are short-lived and sent one at a time, so the size gap between
// `Item` and the small variants costs nothing; boxing would add an
// allocation per frame.
#[allow(clippy::large_enum_variant)]
pub enum BusFrame {
    /// One published item.
    Item(BusItem),
    /// The subscriber was too slow: its `missed` oldest unread items were
    /// dropped. The next frame is the oldest item still queued.
    Lagged {
        /// How many items were dropped. A JSON number; it stays well below
        /// 2^53 in any real session.
        #[ts(type = "number")]
        missed: u64,
    },
    /// The history snapshot is complete; every later item is live.
    SnapshotEnd,
}

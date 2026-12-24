//! Claude Code hook mapping, privacy summaries and `print-settings` (C-46, C-47, C-50).
//!
//! Hook JSON is untrusted. Mapping always returns an [`colmena_contracts::Event`]
//! that [`colmena_contracts::parse_event`] accepts. Unused large fields are
//! skipped with [`serde::de::IgnoredAny`].

#![forbid(unsafe_code)]

pub mod map;
pub mod settings;

pub use map::{map_hook, HookEnv};
pub use settings::{hooks_block, print_settings_json, DEFAULT_EVENTS};

//! Shared types for Colmena.
//!
//! These Rust types are the single source of truth (decision 0002). The
//! TypeScript in `contracts/generated/ts/` is generated from them with `ts-rs`
//! and must never be edited by hand. See `contracts/README.md` for the
//! regenerate command.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod ts_export;

/// Name and version of the running Colmena app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "AppInfo.ts")]
pub struct AppInfo {
    /// Product name, always `"Colmena"`.
    pub name: String,
    /// Workspace version, for example `"0.1.0"`.
    pub version: String,
}

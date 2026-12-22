//! ACP protocol client (`colmena-acp`).
//!
//! T1 is the JSON-RPC client over any [`tokio::io::AsyncRead`] and
//! [`tokio::io::AsyncWrite`]: framing, handshake, prompts, permissions and
//! the limits that keep a bad agent from crashing or freezing Colmena.
//! Mapping to contract events is T2; processes are T3.
//!
//! See `docs/specs/006-acp-adapters/spec.md` (C-67 to C-70).

#![forbid(unsafe_code)]

pub mod client;
pub mod error;
pub mod framing;
pub mod wire;

pub use client::{
    AcpClient, AcpOptions, ClientEvent, PermissionOption, PermissionOutcome, PermissionRequest,
};
pub use error::AcpError;
pub use wire::{ContentBlock, PermissionOptionKind, RpcId, SessionUpdate, StopReason, ToolKind};

/// C-67 requires a dependency on `colmena-contracts`. T2 maps ACP traffic
/// onto those event types; T1 only keeps the crate linked.
pub use colmena_contracts as contracts;

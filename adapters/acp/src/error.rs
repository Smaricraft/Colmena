//! Errors returned by the ACP client.

use std::fmt;

/// Failure of a handshake, a turn, or the session itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcpError {
    /// The agent replied with a protocol version other than 1.
    UnsupportedVersion { agent: u16 },
    /// A handshake step did not get a reply in time.
    Timeout,
    /// `session/new` failed with JSON-RPC `-32000`.
    AuthRequired,
    /// A second prompt was sent while a turn was already running.
    Busy,
    /// After `cancel()`, the prompt reply did not arrive within 10 seconds.
    CancelTimeout,
    /// `answer_permission` named an option that the request did not offer.
    UnknownOption,
    /// `answer_permission` named a request that is unknown or already answered.
    UnknownRequest,
    /// An incoming line exceeded 4 MiB before a newline arrived.
    LineTooLong,
    /// The agent sent 100 lines that were not valid JSON-RPC.
    TooManyBadLines,
    /// A write to the agent did not finish within 5 seconds.
    WriteTimeout,
    /// The agent closed the stream, or the process exited, during a request.
    AgentExited { code: Option<i32> },
    /// The agent answered a request with a JSON-RPC error.
    Rpc { code: i64 },
    /// An I/O error on the agent streams.
    Io(String),
}

impl fmt::Display for AcpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedVersion { agent } => {
                write!(f, "unsupported ACP protocol version {agent}")
            }
            Self::Timeout => write!(f, "ACP handshake timed out"),
            Self::AuthRequired => write!(f, "ACP agent requires authentication"),
            Self::Busy => write!(f, "an ACP prompt turn is already running"),
            Self::CancelTimeout => write!(f, "ACP agent did not stop after cancel"),
            Self::UnknownOption => write!(f, "unknown permission option"),
            Self::UnknownRequest => write!(f, "unknown permission request"),
            Self::LineTooLong => write!(f, "ACP agent line too long"),
            Self::TooManyBadLines => write!(f, "too many invalid lines from ACP agent"),
            Self::WriteTimeout => write!(f, "ACP agent stopped reading"),
            Self::AgentExited { code: Some(code) } => write!(f, "ACP agent exited (code {code})"),
            Self::AgentExited { code: None } => write!(f, "ACP agent exited"),
            Self::Rpc { code } => write!(f, "ACP JSON-RPC error {code}"),
            Self::Io(message) => write!(f, "ACP I/O error: {message}"),
        }
    }
}

impl std::error::Error for AcpError {}

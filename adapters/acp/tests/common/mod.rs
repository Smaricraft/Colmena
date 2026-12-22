//! In-memory ACP agent used by the C-67 to C-70 tests.

#![allow(dead_code)]

use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use colmena_acp::{AcpClient, AcpOptions, ClientEvent};
use serde_json::{json, Value};
use tokio::io::{duplex, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader, DuplexStream};
use tokio::sync::mpsc;

pub const SESSION_ID: &str = "sess_test";
pub const CWD: &str = "/tmp/colmena-acp-test";

pub struct AgentIo {
    pub reader: BufReader<DuplexStream>,
    pub writer: DuplexStream,
}

pub struct Harness {
    pub client: AcpClient,
    pub events: mpsc::Receiver<ClientEvent>,
    pub agent: AgentIo,
}

impl AgentIo {
    pub async fn read_json(&mut self) -> Value {
        let mut line = String::new();
        self.reader
            .read_line(&mut line)
            .await
            .expect("read client line");
        serde_json::from_str(line.trim_end()).expect("client line is JSON")
    }

    pub async fn read_line(&mut self) -> String {
        let mut line = String::new();
        self.reader
            .read_line(&mut line)
            .await
            .expect("read client line");
        line
    }

    pub async fn write_json(&mut self, value: &Value) {
        let mut line = serde_json::to_vec(value).expect("serialize");
        line.push(b'\n');
        self.writer.write_all(&line).await.expect("write");
        self.writer.flush().await.expect("flush");
    }

    pub async fn write_raw(&mut self, bytes: &[u8]) {
        self.writer.write_all(bytes).await.expect("write raw");
        self.writer.flush().await.expect("flush");
    }

    pub async fn reply_ok(&mut self, id: &Value, result: Value) {
        self.write_json(&json!({"jsonrpc":"2.0","id": id, "result": result}))
            .await;
    }

    pub async fn reply_err(&mut self, id: &Value, code: i64, message: &str) {
        self.write_json(&json!({
            "jsonrpc":"2.0",
            "id": id,
            "error": {"code": code, "message": message}
        }))
        .await;
    }
}

pub fn options() -> AcpOptions {
    AcpOptions {
        init_timeout: Duration::from_secs(60),
        client_version: "0.1.0".into(),
    }
}

pub async fn connect_pair() -> (
    impl std::future::Future<
        Output = Result<(AcpClient, mpsc::Receiver<ClientEvent>), colmena_acp::AcpError>,
    >,
    AgentIo,
) {
    let (client_read, agent_write) = duplex(8 * 1024 * 1024);
    let (agent_read, client_write) = duplex(8 * 1024 * 1024);
    let agent = AgentIo {
        reader: BufReader::new(agent_read),
        writer: agent_write,
    };
    let fut = AcpClient::connect(client_read, client_write, Path::new(CWD), options());
    (fut, agent)
}

pub async fn handshake_ok(agent: &mut AgentIo) -> (Value, Value) {
    let init = agent.read_json().await;
    assert_eq!(init["method"], "initialize");
    agent
        .reply_ok(&init["id"], json!({"protocolVersion": 1}))
        .await;
    let new = agent.read_json().await;
    assert_eq!(new["method"], "session/new");
    agent
        .reply_ok(&new["id"], json!({"sessionId": SESSION_ID}))
        .await;
    (init, new)
}

pub async fn ready() -> Harness {
    let (fut, mut agent) = connect_pair().await;
    let handshake = tokio::spawn(async move {
        handshake_ok(&mut agent).await;
        agent
    });
    let (client, events) = fut.await.expect("connect");
    let agent = handshake.await.expect("handshake task");
    Harness {
        client,
        events,
        agent,
    }
}

pub fn permission_request(id: Value, session: &str, options: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "session/request_permission",
        "params": {
            "sessionId": session,
            "toolCall": {
                "toolCallId": "call_001",
                "title": "Edit file",
                "kind": "edit"
            },
            "options": options
        }
    })
}

pub fn expect_connect_err(
    result: Result<(AcpClient, mpsc::Receiver<ClientEvent>), colmena_acp::AcpError>,
) -> colmena_acp::AcpError {
    match result {
        Err(err) => err,
        Ok(_) => panic!("expected connect to fail"),
    }
}

pub async fn recv_event(events: &mut mpsc::Receiver<ClientEvent>) -> ClientEvent {
    tokio::time::timeout(Duration::from_secs(2), events.recv())
        .await
        .expect("event timeout")
        .expect("event channel closed")
}

/// Writer that never completes a write, used for C-70 write timeouts.
pub struct HangWriter;

impl tokio::io::AsyncWrite for HangWriter {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
        _buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::task::Poll::Pending
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Pending
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

/// Writer that forwards to a duplex stream until `hang` is set, then never
/// completes a write. Used to time out a live session.
pub struct HangAfterWriter {
    inner: DuplexStream,
    hang: Arc<AtomicBool>,
}

impl HangAfterWriter {
    pub fn new(inner: DuplexStream, hang: Arc<AtomicBool>) -> Self {
        Self { inner, hang }
    }
}

impl AsyncWrite for HangAfterWriter {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        if self.hang.load(Ordering::SeqCst) {
            Poll::Pending
        } else {
            Pin::new(&mut self.inner).poll_write(cx, buf)
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        if self.hang.load(Ordering::SeqCst) {
            Poll::Pending
        } else {
            Pin::new(&mut self.inner).poll_flush(cx)
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

//! C-70: limits and bad agents.

mod common;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use colmena_acp::framing::MAX_LINE_BYTES;
use colmena_acp::{AcpClient, AcpError, ClientEvent, SessionUpdate};
use common::*;
use serde_json::json;
use tokio::io::{duplex, BufReader};
use tokio::time::advance;

/// C-70: a line over 4 MiB closes the session with LineTooLong.
#[tokio::test]
async fn c70_line_too_long() {
    let mut h = ready().await;
    let mut huge = vec![b'x'; MAX_LINE_BYTES + 1];
    huge.push(b'\n');
    h.agent.write_raw(&huge).await;
    match recv_event(&mut h.events).await {
        ClientEvent::Closed(AcpError::LineTooLong) => {}
        other => panic!("{other:?}"),
    }
}

/// C-70: invalid JSON, UTF-8, batches and responses without id are counted;
/// 100 bad lines close the session.
#[tokio::test]
async fn c70_bad_lines() {
    let mut h = ready().await;
    h.agent.write_raw(b"not json\n").await;
    h.agent.write_raw(&[0xff, b'\n']).await;
    h.agent.write_raw(b"[{\"jsonrpc\":\"2.0\"}]\n").await;
    h.agent
        .write_raw(b"{\"jsonrpc\":\"2.0\",\"result\":{}}\n")
        .await;
    h.agent
        .write_json(&json!({
            "jsonrpc":"2.0",
            "method":"session/update",
            "params":{
                "sessionId": SESSION_ID,
                "update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"ok"}}
            }
        }))
        .await;
    match recv_event(&mut h.events).await {
        ClientEvent::Update(_) => {}
        other => panic!("{other:?}"),
    }

    for _ in 0..96 {
        h.agent.write_raw(b"still not json\n").await;
    }
    match recv_event(&mut h.events).await {
        ClientEvent::Closed(AcpError::TooManyBadLines) => {}
        other => panic!("{other:?}"),
    }
}

/// C-70: if the agent exits during a request, the request fails with AgentExited.
#[tokio::test]
async fn c70_agent_exits_mid_request() {
    let mut h = ready().await;
    let prompt = h.client.prompt("work");
    tokio::pin!(prompt);
    let _req = tokio::select! {
        biased;
        result = &mut prompt => panic!("prompt ended early: {result:?}"),
        req = h.agent.read_json() => req,
    };
    drop(h.agent);
    let err = prompt.await.expect_err("agent exited");
    assert_eq!(err, AcpError::AgentExited { code: None });
}

/// C-70: a write that does not finish in 5 seconds closes with WriteTimeout.
#[tokio::test(start_paused = true)]
async fn c70_agent_stops_reading() {
    let (client_read, _agent_write) = duplex(64);
    let connect = AcpClient::connect(client_read, HangWriter, Path::new(CWD), options());
    tokio::pin!(connect);
    tokio::select! {
        biased;
        result = &mut connect => {
            let _ = result;
            panic!("connect finished early");
        }
        _ = tokio::task::yield_now() => {}
    }
    advance(Duration::from_secs(5)).await;
    let err = expect_connect_err(connect.await);
    assert_eq!(err, AcpError::WriteTimeout);
}

/// C-70: a write that hangs while answering a permission closes with WriteTimeout.
#[tokio::test(start_paused = true)]
async fn c70_write_timeout_mid_session() {
    let (client_read, agent_write) = duplex(8 * 1024 * 1024);
    let (agent_read, client_write) = duplex(8 * 1024 * 1024);
    let hang = Arc::new(AtomicBool::new(false));
    let mut agent = AgentIo {
        reader: BufReader::new(agent_read),
        writer: agent_write,
    };
    let connect = AcpClient::connect(
        client_read,
        HangAfterWriter::new(client_write, Arc::clone(&hang)),
        Path::new(CWD),
        options(),
    );
    let handshake = tokio::spawn(async move {
        handshake_ok(&mut agent).await;
        agent
    });
    let (client, mut events) = connect.await.expect("connect");
    let mut agent = handshake.await.expect("handshake task");

    agent
        .write_json(&permission_request(
            json!(5),
            SESSION_ID,
            json!([
                {"optionId":"allow-once","name":"Allow once","kind":"allow_once"},
                {"optionId":"reject-once","name":"Reject","kind":"reject_once"}
            ]),
        ))
        .await;
    let perm = match recv_event(&mut events).await {
        ClientEvent::Permission(p) => p,
        other => panic!("{other:?}"),
    };

    hang.store(true, Ordering::SeqCst);
    let answer = client.answer_permission(perm.request, "reject-once");
    tokio::pin!(answer);
    tokio::select! {
        biased;
        result = &mut answer => panic!("answer finished early: {result:?}"),
        _ = tokio::task::yield_now() => {}
    }
    advance(Duration::from_secs(5)).await;
    let err = answer.await.expect_err("write timeout");
    assert_eq!(err, AcpError::WriteTimeout);
    match recv_event(&mut events).await {
        ClientEvent::Closed(AcpError::WriteTimeout) => {}
        other => panic!("{other:?}"),
    }
}

/// C-70: session notifications reach the owner in the order they were read.
#[tokio::test]
async fn c70_notifications_in_order() {
    let mut h = ready().await;
    for text in ["one", "two", "three"] {
        h.agent
            .write_json(&json!({
                "jsonrpc":"2.0",
                "method":"session/update",
                "params":{
                    "sessionId": SESSION_ID,
                    "update":{
                        "sessionUpdate":"agent_message_chunk",
                        "content":{"type":"text","text": text}
                    }
                }
            }))
            .await;
    }
    for expected in ["one", "two", "three"] {
        match recv_event(&mut h.events).await {
            ClientEvent::Update(SessionUpdate::AgentMessageChunk { content, .. }) => {
                assert_eq!(
                    content,
                    colmena_acp::ContentBlock::Text {
                        text: expected.into()
                    }
                );
            }
            other => panic!("{other:?}"),
        }
    }
}

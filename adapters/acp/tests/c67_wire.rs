//! C-67: crate, framing and ACP wire types.

mod common;

use std::path::Path;

use colmena_acp::framing::{IncomingLine, LineReader, MAX_LINE_BYTES};
use colmena_acp::wire::{parse_rpc_line, RpcId, RpcMessage, SessionUpdate, StopReason, ToolKind};
use colmena_acp::PermissionOptionKind;
use common::*;
use serde_json::{json, Value};
use tokio::io::{duplex, AsyncWriteExt};

fn fixture_lines() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/acp_docs.jsonl");
    std::fs::read_to_string(path)
        .expect("fixtures")
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// C-67: fixture lines from the ACP docs round-trip through the wire types.
#[test]
fn c67_round_trip_messages() {
    let lines = fixture_lines();
    assert!(
        lines.len() >= 12,
        "expected a fixture for every request, response and notification"
    );
    for line in lines {
        let parsed = parse_rpc_line(&line).unwrap_or_else(|e| panic!("{line}: {e:?}"));
        match parsed {
            RpcMessage::Request { id, method, params } => {
                let encoded = json!({"jsonrpc":"2.0","id": id, "method": method, "params": params});
                let again = parse_rpc_line(&encoded.to_string()).expect("reparse request");
                match again {
                    RpcMessage::Request {
                        method: m2,
                        params: p2,
                        ..
                    } => {
                        assert_eq!(m2, method);
                        assert_eq!(p2, params);
                    }
                    other => panic!("expected request, got {other:?}"),
                }
                if method == "session/request_permission" {
                    let _: colmena_acp::wire::RequestPermissionParams =
                        serde_json::from_value(params).expect("permission params");
                }
            }
            RpcMessage::Notification { method, params } => {
                let encoded = json!({"jsonrpc":"2.0","method": method, "params": params});
                let again = parse_rpc_line(&encoded.to_string()).expect("reparse notification");
                match again {
                    RpcMessage::Notification {
                        method: m2,
                        params: p2,
                        ..
                    } => {
                        assert_eq!(m2, method);
                        assert_eq!(p2, params);
                    }
                    other => panic!("expected notification, got {other:?}"),
                }
                if method == "session/update" {
                    let _: colmena_acp::wire::SessionNotification =
                        serde_json::from_value(params).expect("session update");
                }
            }
            RpcMessage::Response { id, outcome } => {
                let encoded = match &outcome {
                    Ok(result) => json!({"jsonrpc":"2.0","id": id, "result": result}),
                    Err(err) => json!({"jsonrpc":"2.0","id": id, "error": err}),
                };
                let again = parse_rpc_line(&encoded.to_string()).expect("reparse response");
                match again {
                    RpcMessage::Response {
                        outcome: outcome2, ..
                    } => assert_eq!(outcome2, outcome),
                    other => panic!("expected response, got {other:?}"),
                }
            }
        }
    }
}

/// C-67: unknown fields are ignored and unknown enum values stay readable.
#[test]
fn c67_unknown_fields_and_variants() {
    let update: SessionUpdate = serde_json::from_value(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "hi", "extra": true},
        "brandNewField": 1
    }))
    .expect("unknown fields ignored");
    match update {
        SessionUpdate::AgentMessageChunk { content, .. } => {
            assert_eq!(
                content,
                colmena_acp::ContentBlock::Text { text: "hi".into() }
            );
        }
        other => panic!("{other:?}"),
    }

    let unknown: SessionUpdate = serde_json::from_value(json!({
        "sessionUpdate": "notice",
        "title": "later"
    }))
    .expect("unknown update");
    assert_eq!(unknown, SessionUpdate::Unknown);

    let kind: ToolKind = serde_json::from_value(json!("teleport")).expect("tool kind");
    assert_eq!(kind, ToolKind::Other);

    let stop: StopReason = serde_json::from_value(json!("future_reason")).expect("stop");
    assert_eq!(stop, StopReason::Unknown);

    let perm: PermissionOptionKind = serde_json::from_value(json!("ask_later")).expect("kind");
    assert_eq!(perm, PermissionOptionKind::Unknown);
}

/// C-67: CRLF is stripped, blank lines are skipped, and a last line with no
/// newline is dropped as a bad line.
#[tokio::test]
async fn c67_crlf_blank_and_unterminated_lines() {
    let (client, mut agent) = duplex(1024);
    let writer = tokio::spawn(async move {
        agent
            .write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"session/cancel\",\"params\":{}}\r\n")
            .await
            .unwrap();
        agent.write_all(b"\n\r\n").await.unwrap();
        agent
            .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n")
            .await
            .unwrap();
        agent.write_all(b"unterminated").await.unwrap();
        drop(agent);
    });

    let mut reader = LineReader::new(client);
    match reader.next_line().await.unwrap() {
        IncomingLine::Text(text) => {
            assert!(text.contains("session/cancel"));
            assert!(!text.ends_with('\r'));
        }
        other => panic!("{other:?}"),
    }
    match reader.next_line().await.unwrap() {
        IncomingLine::Text(text) => assert!(text.contains("\"id\":1")),
        other => panic!("{other:?}"),
    }
    assert_eq!(reader.next_line().await.unwrap(), IncomingLine::Bad);
    assert_eq!(reader.next_line().await.unwrap(), IncomingLine::Eof);
    writer.await.unwrap();

    const { assert!(MAX_LINE_BYTES == 4 * 1024 * 1024) };
}

/// C-67: agent ids that are strings or numbers are echoed unchanged.
#[tokio::test]
async fn c67_string_and_number_ids() {
    let mut h = ready().await;

    h.agent
        .write_json(&permission_request(
            json!("perm-string"),
            SESSION_ID,
            json!([
                {"optionId":"allow-once","name":"Allow once","kind":"allow_once"},
                {"optionId":"reject-once","name":"Reject","kind":"reject_once"}
            ]),
        ))
        .await;
    let event = recv_event(&mut h.events).await;
    let request = match event {
        colmena_acp::ClientEvent::Permission(p) => p.request,
        other => panic!("{other:?}"),
    };
    h.client
        .answer_permission(request, "reject-once")
        .await
        .unwrap();
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!("perm-string"));
    assert_eq!(reply["result"]["outcome"]["optionId"], "reject-once");
    match recv_event(&mut h.events).await {
        colmena_acp::ClientEvent::PermissionClosed { .. } => {}
        other => panic!("{other:?}"),
    }

    h.agent
        .write_json(&permission_request(
            json!(42),
            SESSION_ID,
            json!([
                {"optionId":"allow-once","name":"Allow once","kind":"allow_once"},
                {"optionId":"reject-once","name":"Reject","kind":"reject_once"}
            ]),
        ))
        .await;
    let event = recv_event(&mut h.events).await;
    let request = match event {
        colmena_acp::ClientEvent::Permission(p) => p.request,
        other => panic!("{other:?}"),
    };
    h.client
        .answer_permission(request, "allow-once")
        .await
        .unwrap();
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(42));

    let parsed =
        parse_rpc_line(r#"{"jsonrpc":"2.0","id":"abc","method":"x","params":{}}"#).unwrap();
    match parsed {
        RpcMessage::Request { id, .. } => assert_eq!(id, RpcId::String("abc".into())),
        other => panic!("{other:?}"),
    }

    let _ = Value::Null;
}

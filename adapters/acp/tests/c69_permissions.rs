//! C-69: permission requests and unknown agent methods.

mod common;

use std::time::Duration;

use colmena_acp::{AcpError, ClientEvent, PermissionOptionKind, StopReason};
use common::*;
use serde_json::json;
use tokio::time::advance;

fn allow_reject() -> serde_json::Value {
    json!([
        {"optionId":"allow-once","name":"Allow once","kind":"allow_once"},
        {"optionId":"reject-once","name":"Reject","kind":"reject_once"}
    ])
}

/// C-69: a permission request reaches the owner and the chosen option is sent back.
#[tokio::test]
async fn c69_permission_round_trip() {
    let mut h = ready().await;
    h.agent
        .write_json(&permission_request(json!(5), SESSION_ID, allow_reject()))
        .await;
    let perm = match recv_event(&mut h.events).await {
        ClientEvent::Permission(p) => p,
        other => panic!("{other:?}"),
    };
    assert_eq!(perm.tool_call_id, "call_001");
    assert_eq!(perm.title, "Edit file");
    assert_eq!(perm.kind, colmena_acp::ToolKind::Edit);
    assert_eq!(perm.options.len(), 2);
    assert_eq!(perm.options[0].kind, PermissionOptionKind::AllowOnce);
    assert_eq!(perm.request.get_version_num(), 7);

    h.client
        .answer_permission(perm.request, "allow-once")
        .await
        .unwrap();
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(5));
    assert_eq!(
        reply["result"],
        json!({"outcome":{"outcome":"selected","optionId":"allow-once"}})
    );
    match recv_event(&mut h.events).await {
        ClientEvent::PermissionClosed { request, .. } => assert_eq!(request, perm.request),
        other => panic!("{other:?}"),
    }

    assert_eq!(
        h.client.answer_permission(perm.request, "allow-once").await,
        Err(AcpError::UnknownRequest)
    );
}

/// C-69: an option id that was not offered is rejected.
#[tokio::test]
async fn c69_unknown_option_rejected() {
    let mut h = ready().await;
    h.agent
        .write_json(&permission_request(json!(5), SESSION_ID, allow_reject()))
        .await;
    let perm = match recv_event(&mut h.events).await {
        ClientEvent::Permission(p) => p,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        h.client.answer_permission(perm.request, "nope").await,
        Err(AcpError::UnknownOption)
    );
    h.client
        .answer_permission(perm.request, "reject-once")
        .await
        .unwrap();
}

/// C-69: after 5 minutes the client picks the first reject_once option.
#[tokio::test(start_paused = true)]
async fn c69_timeout_picks_reject_once() {
    let mut h = ready().await;
    h.agent
        .write_json(&permission_request(
            json!(5),
            SESSION_ID,
            json!([
                {"optionId":"allow-once","name":"Allow once","kind":"allow_once"},
                {"optionId":"reject-always","name":"Never","kind":"reject_always"},
                {"optionId":"reject-once","name":"Reject","kind":"reject_once"}
            ]),
        ))
        .await;
    match recv_event(&mut h.events).await {
        ClientEvent::Permission(_) => {}
        other => panic!("{other:?}"),
    }
    advance(Duration::from_secs(5 * 60)).await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(5));
    assert_eq!(
        reply["result"],
        json!({"outcome":{"outcome":"selected","optionId":"reject-once"}})
    );
}

/// C-69: with only allow options, a timeout cancels the turn and never auto-allows.
#[tokio::test(start_paused = true)]
async fn c69_never_auto_allows() {
    let mut h = ready().await;
    let prompt = h.client.prompt("work");
    tokio::pin!(prompt);
    let req = tokio::select! {
        biased;
        result = &mut prompt => panic!("prompt ended early: {result:?}"),
        req = h.agent.read_json() => req,
    };
    h.agent
        .write_json(&permission_request(
            json!(5),
            SESSION_ID,
            json!([
                {"optionId":"allow-once","name":"Allow once","kind":"allow_once"},
                {"optionId":"allow-always","name":"Always","kind":"allow_always"}
            ]),
        ))
        .await;
    match recv_event(&mut h.events).await {
        ClientEvent::Permission(_) => {}
        other => panic!("{other:?}"),
    }
    advance(Duration::from_secs(5 * 60)).await;
    let first = h.agent.read_json().await;
    let second = h.agent.read_json().await;
    let messages = [first, second];
    assert!(messages.iter().any(|m| {
        m["id"] == json!(5) && m["result"] == json!({"outcome":{"outcome":"cancelled"}})
    }));
    assert!(messages.iter().any(|m| m["method"] == "session/cancel"));
    h.agent
        .reply_ok(&req["id"], json!({"stopReason":"cancelled"}))
        .await;
    assert_eq!(prompt.await.unwrap(), StopReason::Cancelled);
}

/// C-69: a 17th pending permission is answered automatically.
#[tokio::test]
async fn c69_pending_cap() {
    let mut h = ready().await;
    for i in 0..16 {
        h.agent
            .write_json(&permission_request(json!(i), SESSION_ID, allow_reject()))
            .await;
        match recv_event(&mut h.events).await {
            ClientEvent::Permission(_) => {}
            other => panic!("{other:?}"),
        }
    }
    h.agent
        .write_json(&permission_request(json!(16), SESSION_ID, allow_reject()))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(16));
    assert_eq!(
        reply["result"],
        json!({"outcome":{"outcome":"selected","optionId":"reject-once"}})
    );
}

/// C-69: title, name and optionId longer than 4 KiB get -32602.
#[tokio::test]
async fn c69_permission_fields_capped_at_4kib() {
    let mut h = ready().await;
    let too_long = "x".repeat(colmena_acp::client::MAX_PERMISSION_FIELD + 1);

    h.agent
        .write_json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "session/request_permission",
            "params": {
                "sessionId": SESSION_ID,
                "toolCall": {
                    "toolCallId": "call_001",
                    "title": too_long.clone(),
                    "kind": "edit"
                },
                "options": [{"optionId":"reject-once","name":"Reject","kind":"reject_once"}]
            }
        }))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(1));
    assert_eq!(reply["error"]["code"], -32602);

    h.agent
        .write_json(&permission_request(
            json!(2),
            SESSION_ID,
            json!([{"optionId":"reject-once","name": too_long.clone(), "kind":"reject_once"}]),
        ))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(2));
    assert_eq!(reply["error"]["code"], -32602);

    h.agent
        .write_json(&permission_request(
            json!(3),
            SESSION_ID,
            json!([{"optionId": too_long, "name": "Reject", "kind":"reject_once"}]),
        ))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(3));
    assert_eq!(reply["error"]["code"], -32602);

    let idle = tokio::time::timeout(Duration::from_millis(50), h.events.recv()).await;
    assert!(
        idle.is_err(),
        "oversized permission fields must not reach the owner"
    );
}

/// C-69: dropping the client aborts the 5-minute permission timer.
#[tokio::test(start_paused = true)]
async fn c69_permission_timer_aborts_on_drop() {
    let mut h = ready().await;
    h.agent
        .write_json(&permission_request(
            json!(5),
            SESSION_ID,
            json!([
                {"optionId":"allow-once","name":"Allow once","kind":"allow_once"},
                {"optionId":"reject-once","name":"Reject","kind":"reject_once"}
            ]),
        ))
        .await;
    match recv_event(&mut h.events).await {
        ClientEvent::Permission(_) => {}
        other => panic!("{other:?}"),
    }

    drop(h.client);
    drop(h.events);
    tokio::task::yield_now().await;
    advance(Duration::from_secs(5 * 60)).await;
    let got = tokio::time::timeout(Duration::from_millis(50), h.agent.read_line()).await;
    match got {
        Err(_) => {}
        Ok(line) if line.is_empty() => {}
        Ok(line) => panic!("permission timer wrote after drop: {line}"),
    }
}

/// C-69: empty options, 17 options, and a non-string kind get -32602.
#[tokio::test]
async fn c69_malformed_permission_requests() {
    let mut h = ready().await;
    h.agent
        .write_json(&permission_request(json!(1), SESSION_ID, json!([])))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["error"]["code"], -32602);

    let mut too_many = Vec::new();
    for i in 0..17 {
        too_many.push(json!({"optionId": format!("o{i}"), "name": "n", "kind": "allow_once"}));
    }
    h.agent
        .write_json(&permission_request(json!(2), SESSION_ID, json!(too_many)))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["error"]["code"], -32602);

    h.agent
        .write_json(&permission_request(
            json!(3),
            SESSION_ID,
            json!([{"optionId":"a","name":"A","kind": 1}]),
        ))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["error"]["code"], -32602);

    let idle = tokio::time::timeout(Duration::from_millis(50), h.events.recv()).await;
    assert!(idle.is_err(), "malformed requests must not reach the owner");
}

/// C-69: an unknown option kind is shown and can be chosen, never auto-picked.
#[tokio::test(start_paused = true)]
async fn c69_unknown_option_kind() {
    let mut h = ready().await;
    h.agent
        .write_json(&permission_request(
            json!(5),
            SESSION_ID,
            json!([
                {"optionId":"mystery","name":"Mystery","kind":"maybe"},
                {"optionId":"reject-once","name":"Reject","kind":"reject_once"}
            ]),
        ))
        .await;
    let perm = match recv_event(&mut h.events).await {
        ClientEvent::Permission(p) => p,
        other => panic!("{other:?}"),
    };
    assert_eq!(perm.options[0].kind, PermissionOptionKind::Unknown);
    h.client
        .answer_permission(perm.request, "mystery")
        .await
        .unwrap();
    let reply = h.agent.read_json().await;
    assert_eq!(reply["result"]["outcome"]["optionId"], "mystery");
    match recv_event(&mut h.events).await {
        ClientEvent::PermissionClosed { .. } => {}
        other => panic!("{other:?}"),
    }

    h.agent
        .write_json(&permission_request(
            json!(6),
            SESSION_ID,
            json!([
                {"optionId":"mystery","name":"Mystery","kind":"maybe"},
                {"optionId":"reject-once","name":"Reject","kind":"reject_once"}
            ]),
        ))
        .await;
    match recv_event(&mut h.events).await {
        ClientEvent::Permission(_) => {}
        other => panic!("{other:?}"),
    }
    advance(Duration::from_secs(5 * 60)).await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["result"]["outcome"]["optionId"], "reject-once");
}

/// C-69: fs and terminal methods get -32601 for string and number ids.
#[tokio::test]
async fn c69_fs_and_terminal_get_method_not_found() {
    let mut h = ready().await;
    h.agent
        .write_json(&json!({
            "jsonrpc":"2.0",
            "id": "fs-1",
            "method": "fs/read_text_file",
            "params": {"path": "/tmp/x"}
        }))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!("fs-1"));
    assert_eq!(reply["error"]["code"], -32601);

    h.agent
        .write_json(&json!({
            "jsonrpc":"2.0",
            "id": 11,
            "method": "terminal/create",
            "params": {}
        }))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(11));
    assert_eq!(reply["error"]["code"], -32601);

    h.agent
        .write_json(&json!({
            "jsonrpc":"2.0",
            "method": "unknown/notification",
            "params": {}
        }))
        .await;
    h.agent
        .write_json(&json!({
            "jsonrpc":"2.0",
            "method":"session/update",
            "params":{
                "sessionId": SESSION_ID,
                "update":{"sessionUpdate":"current_mode_update","currentModeId":"ask"}
            }
        }))
        .await;
    match recv_event(&mut h.events).await {
        ClientEvent::Update(_) => {}
        other => panic!("{other:?}"),
    }
}

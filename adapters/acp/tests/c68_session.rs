//! C-68: handshake, prompt, cancel and session checks.

mod common;

use std::time::Duration;

use colmena_acp::{AcpError, ClientEvent, StopReason};
use common::*;
use serde_json::json;
use tokio::time::advance;

/// C-68: initialize sends protocol version 1 and the exact client capabilities.
#[tokio::test]
async fn c68_initialize_and_new_session() {
    let (fut, mut agent) = connect_pair().await;
    let driver = tokio::spawn(async move {
        let init = agent.read_json().await;
        assert_eq!(init["method"], "initialize");
        assert_eq!(init["params"]["protocolVersion"], 1);
        assert_eq!(init["params"]["clientInfo"]["name"], "colmena");
        assert_eq!(init["params"]["clientInfo"]["version"], "0.1.0");
        assert_eq!(
            init["params"]["clientCapabilities"]["fs"]["readTextFile"],
            false
        );
        assert_eq!(
            init["params"]["clientCapabilities"]["fs"]["writeTextFile"],
            false
        );
        assert_eq!(init["params"]["clientCapabilities"]["terminal"], false);
        agent
            .reply_ok(&init["id"], json!({"protocolVersion": 1}))
            .await;
        let new = agent.read_json().await;
        assert_eq!(new["method"], "session/new");
        assert_eq!(new["params"]["cwd"], CWD);
        assert_eq!(new["params"]["mcpServers"], json!([]));
        agent
            .reply_ok(&new["id"], json!({"sessionId": SESSION_ID}))
            .await;
        agent
    });
    let (client, _events) = fut.await.expect("connect");
    let _agent = driver.await.unwrap();
    assert_eq!(client.session_id().await.as_deref(), Some(SESSION_ID));
}

/// C-68: a protocolVersion other than 1 fails with UnsupportedVersion.
#[tokio::test]
async fn c68_rejects_other_version() {
    let (fut, mut agent) = connect_pair().await;
    let driver = tokio::spawn(async move {
        let init = agent.read_json().await;
        agent
            .reply_ok(&init["id"], json!({"protocolVersion": 2}))
            .await;
    });
    let err = expect_connect_err(fut.await);
    driver.await.unwrap();
    assert_eq!(err, AcpError::UnsupportedVersion { agent: 2 });
}

/// C-68: session/new error -32000 is AuthRequired.
#[tokio::test]
async fn c68_auth_required() {
    let (fut, mut agent) = connect_pair().await;
    let driver = tokio::spawn(async move {
        let init = agent.read_json().await;
        agent
            .reply_ok(&init["id"], json!({"protocolVersion": 1}))
            .await;
        let new = agent.read_json().await;
        agent.reply_err(&new["id"], -32000, "auth").await;
    });
    let err = expect_connect_err(fut.await);
    driver.await.unwrap();
    assert_eq!(err, AcpError::AuthRequired);
}

/// C-68: initialize and session/new time out after 60 seconds.
#[tokio::test(start_paused = true)]
async fn c68_handshake_timeouts() {
    let (fut, mut agent) = connect_pair().await;
    let wait_init = tokio::spawn(async move {
        let init = agent.read_json().await;
        (init, agent)
    });
    tokio::pin!(fut);
    let (init, agent) = tokio::select! {
        biased;
        result = &mut fut => {
            let _ = result;
            panic!("connect finished early");
        }
        pair = wait_init => pair.unwrap(),
    };
    assert_eq!(init["method"], "initialize");
    advance(Duration::from_secs(60)).await;
    let err = expect_connect_err(fut.await);
    assert_eq!(err, AcpError::Timeout);
    drop(agent);

    let (fut, mut agent) = connect_pair().await;
    let driver = tokio::spawn(async move {
        let init = agent.read_json().await;
        agent
            .reply_ok(&init["id"], json!({"protocolVersion": 1}))
            .await;
        let new = agent.read_json().await;
        (new, agent)
    });
    tokio::pin!(fut);
    let (new, agent) = tokio::select! {
        biased;
        result = &mut fut => {
            let _ = result;
            panic!("connect finished early");
        }
        pair = driver => pair.unwrap(),
    };
    assert_eq!(new["method"], "session/new");
    advance(Duration::from_secs(60)).await;
    let err = expect_connect_err(fut.await);
    assert_eq!(err, AcpError::Timeout);
    drop(agent);
}

/// C-68: prompt returns each stop reason, including an unknown one.
#[tokio::test]
async fn c68_prompt_stop_reasons() {
    let reasons = [
        ("end_turn", StopReason::EndTurn),
        ("max_tokens", StopReason::MaxTokens),
        ("max_turn_requests", StopReason::MaxTurnRequests),
        ("refusal", StopReason::Refusal),
        ("cancelled", StopReason::Cancelled),
        ("something_else", StopReason::Unknown),
    ];
    for (wire, expected) in reasons {
        let mut h = ready().await;
        let prompt = h.client.prompt("hello");
        tokio::pin!(prompt);
        let req = tokio::select! {
            biased;
            result = &mut prompt => panic!("prompt ended early: {result:?}"),
            req = h.agent.read_json() => req,
        };
        assert_eq!(req["method"], "session/prompt");
        assert_eq!(req["params"]["sessionId"], SESSION_ID);
        assert_eq!(
            req["params"]["prompt"],
            json!([{ "type": "text", "text": "hello" }])
        );
        h.agent
            .reply_ok(&req["id"], json!({"stopReason": wire}))
            .await;
        assert_eq!(prompt.await.unwrap(), expected);
    }
}

/// C-68: dropping a prompt future clears the turn so a later prompt can run.
#[tokio::test]
async fn c68_dropped_prompt_can_prompt_again() {
    let mut h = ready().await;
    {
        let prompt = h.client.prompt("one");
        tokio::pin!(prompt);
        let _req = tokio::select! {
            biased;
            result = &mut prompt => panic!("prompt ended early: {result:?}"),
            req = h.agent.read_json() => req,
        };
    }
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }

    let prompt = h.client.prompt("two");
    tokio::pin!(prompt);
    let req = tokio::select! {
        biased;
        result = &mut prompt => panic!("prompt ended early: {result:?}"),
        req = h.agent.read_json() => req,
    };
    assert_eq!(req["method"], "session/prompt");
    assert_eq!(
        req["params"]["prompt"],
        json!([{ "type": "text", "text": "two" }])
    );
    h.agent
        .reply_ok(&req["id"], json!({"stopReason": "end_turn"}))
        .await;
    assert_eq!(prompt.await.unwrap(), StopReason::EndTurn);
}

/// C-68: a second prompt while a turn is running fails with Busy.
#[tokio::test]
async fn c68_second_prompt_is_busy() {
    let mut h = ready().await;
    let prompt = h.client.prompt("one");
    tokio::pin!(prompt);
    let req = tokio::select! {
        biased;
        result = &mut prompt => panic!("prompt ended early: {result:?}"),
        req = h.agent.read_json() => req,
    };
    assert_eq!(h.client.prompt("two").await, Err(AcpError::Busy));
    h.agent
        .reply_ok(&req["id"], json!({"stopReason": "end_turn"}))
        .await;
    assert_eq!(prompt.await.unwrap(), StopReason::EndTurn);
}

/// C-68: cancel sends session/cancel and answers pending permissions with cancelled.
#[tokio::test]
async fn c68_cancel_answers_pending_permissions() {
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
            json!("p1"),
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

    h.client.cancel().await.unwrap();
    let cancel = h.agent.read_json().await;
    assert_eq!(
        cancel,
        json!({"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId": SESSION_ID}})
    );
    let perm_reply = h.agent.read_json().await;
    assert_eq!(perm_reply["id"], json!("p1"));
    assert_eq!(
        perm_reply["result"],
        json!({"outcome":{"outcome":"cancelled"}})
    );

    h.agent
        .reply_ok(&req["id"], json!({"stopReason": "cancelled"}))
        .await;
    assert_eq!(prompt.await.unwrap(), StopReason::Cancelled);
}

/// C-68: cancel with a silent agent waits, and the turn can still finish.
#[tokio::test(start_paused = true)]
async fn c68_cancel_while_silent() {
    let mut h = ready().await;
    let prompt = h.client.prompt("work");
    tokio::pin!(prompt);
    let req = tokio::select! {
        biased;
        result = &mut prompt => panic!("prompt ended early: {result:?}"),
        req = h.agent.read_json() => req,
    };
    h.client.cancel().await.unwrap();
    let cancel = h.agent.read_json().await;
    assert_eq!(cancel["method"], "session/cancel");
    advance(Duration::from_secs(9)).await;
    h.agent
        .reply_ok(&req["id"], json!({"stopReason": "cancelled"}))
        .await;
    assert_eq!(prompt.await.unwrap(), StopReason::Cancelled);
}

/// C-68: if the prompt reply is missing 10 seconds after cancel, the session closes.
#[tokio::test(start_paused = true)]
async fn c68_cancel_timeout_closes() {
    let mut h = ready().await;
    let prompt = h.client.prompt("work");
    tokio::pin!(prompt);
    let _req = tokio::select! {
        biased;
        result = &mut prompt => panic!("prompt ended early: {result:?}"),
        req = h.agent.read_json() => req,
    };
    h.client.cancel().await.unwrap();
    let cancel = h.agent.read_json().await;
    assert_eq!(cancel["method"], "session/cancel");
    advance(Duration::from_secs(10)).await;
    let err = prompt.await.expect_err("cancel timeout");
    assert_eq!(err, AcpError::CancelTimeout);
    match recv_event(&mut h.events).await {
        ClientEvent::Closed(AcpError::CancelTimeout) => {}
        other => panic!("{other:?}"),
    }
}

/// C-68: cancel with no turn running does nothing.
#[tokio::test]
async fn c68_cancel_without_turn() {
    let mut h = ready().await;
    h.client.cancel().await.unwrap();
    let idle = tokio::time::timeout(Duration::from_millis(50), h.agent.read_json()).await;
    assert!(idle.is_err(), "cancel without a turn must not write");
}

/// C-68: updates for another session are ignored; permission requests get -32602.
#[tokio::test]
async fn c68_other_session_id() {
    let mut h = ready().await;
    h.agent
        .write_json(&json!({
            "jsonrpc":"2.0",
            "method":"session/update",
            "params":{
                "sessionId":"other",
                "update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"nope"}}
            }
        }))
        .await;
    h.agent
        .write_json(&json!({
            "jsonrpc":"2.0",
            "method":"session/update",
            "params":{
                "sessionId": SESSION_ID,
                "update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"yes"}}
            }
        }))
        .await;
    match recv_event(&mut h.events).await {
        ClientEvent::Update(colmena_acp::SessionUpdate::AgentMessageChunk { content, .. }) => {
            assert_eq!(
                content,
                colmena_acp::ContentBlock::Text { text: "yes".into() }
            );
        }
        other => panic!("{other:?}"),
    }

    h.agent
        .write_json(&permission_request(
            json!(9),
            "other",
            json!([{"optionId":"reject-once","name":"Reject","kind":"reject_once"}]),
        ))
        .await;
    let reply = h.agent.read_json().await;
    assert_eq!(reply["id"], json!(9));
    assert_eq!(reply["error"]["code"], -32602);

    h.agent
        .write_json(&json!({"jsonrpc":"2.0","id": 999, "result": {}}))
        .await;
    h.agent
        .write_json(&json!({
            "jsonrpc":"2.0",
            "method":"session/update",
            "params":{
                "sessionId": SESSION_ID,
                "update":{"sessionUpdate":"plan","entries":[]}
            }
        }))
        .await;
    match recv_event(&mut h.events).await {
        ClientEvent::Update(colmena_acp::SessionUpdate::Plan { .. }) => {}
        other => panic!("{other:?}"),
    }
}

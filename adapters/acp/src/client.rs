//! ACP client over any async reader and writer (C-68 to C-70).
//!
//! ## Backpressure
//!
//! [`AcpClient::connect`] returns a bounded event channel of
//! [`EVENT_CHANNEL_BOUND`] items. The owner must drain it. The reader never
//! waits on that channel: if it is full, the new event is dropped with
//! `try_send` so a stalled owner cannot freeze the session, hang `prompt()`,
//! or block `Closed`. Dropped updates are not replayed. A dropped
//! `Permission` leaves the request pending until the owner answers, the
//! 5-minute timeout fires, or the turn is cancelled.

use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use std::sync::Mutex as StdMutex;

use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot, Mutex};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::error::AcpError;
use crate::framing::{encode_line, IncomingLine, LineReader};
use crate::wire::{
    error_value, notification_value, parse_rpc_line, request_value, result_value, InitializeResult,
    NewSessionResult, PermissionOptionKind, PromptResult, RequestPermissionParams, RpcId,
    RpcMessage, SessionNotification, SessionUpdate, StopReason, ToolKind, AUTH_REQUIRED,
    INVALID_PARAMS, METHOD_NOT_FOUND, PROTOCOL_VERSION,
};

/// Bound on the event channel returned by [`AcpClient::connect`].
pub const EVENT_CHANNEL_BOUND: usize = 1_024;
/// Default handshake timeout.
pub const DEFAULT_INIT_TIMEOUT: Duration = Duration::from_secs(60);
/// Timeout for `session/new`.
pub const SESSION_NEW_TIMEOUT: Duration = Duration::from_secs(60);
/// How long to wait for the prompt reply after `cancel()`.
pub const CANCEL_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a permission request may wait for the owner.
pub const PERMISSION_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// Deadline for one write to the agent.
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
/// Most permission requests pending at once.
pub const MAX_PENDING_PERMISSIONS: usize = 16;
/// Most options on one permission request.
pub const MAX_PERMISSION_OPTIONS: usize = 16;
/// Bad lines that close the session.
pub const MAX_BAD_LINES: u32 = 100;
/// Longest permission `title`, option `name` or `optionId`, in bytes.
pub const MAX_PERMISSION_FIELD: usize = 4 * 1024;

/// Options for [`AcpClient::connect`].
#[derive(Debug, Clone)]
pub struct AcpOptions {
    /// How long to wait for the `initialize` reply. Default 60 seconds.
    pub init_timeout: Duration,
    /// Version string sent as `clientInfo.version`.
    pub client_version: String,
}

impl Default for AcpOptions {
    fn default() -> Self {
        Self {
            init_timeout: DEFAULT_INIT_TIMEOUT,
            client_version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
}

/// One permission option shown to the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionOption {
    /// Id the owner passes to [`AcpClient::answer_permission`].
    pub option_id: String,
    /// Agent-authored label.
    pub name: String,
    /// Kind hint. Unknown strings become [`PermissionOptionKind::Unknown`].
    pub kind: PermissionOptionKind,
}

/// A permission request that reached the session owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionRequest {
    /// Local UUID v7 id, never the agent's JSON-RPC id.
    pub request: Uuid,
    /// Tool call that needs permission.
    pub tool_call_id: String,
    /// Tool kind.
    pub kind: ToolKind,
    /// Agent-authored title. Stays local (C-72).
    pub title: String,
    /// Options the user may choose.
    pub options: Vec<PermissionOption>,
}

/// How a permission request was closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionOutcome {
    /// An option was selected, by the owner or by the timeout rule.
    Selected {
        /// Chosen option id.
        option_id: String,
    },
    /// The turn was cancelled.
    Cancelled,
}

/// Events delivered to the session owner, in read order.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    /// A `session/update` for this session.
    Update(SessionUpdate),
    /// A permission request the owner must answer.
    Permission(PermissionRequest),
    /// A permission request that is no longer pending.
    PermissionClosed {
        /// Local request id.
        request: Uuid,
        /// How it closed.
        outcome: PermissionOutcome,
    },
    /// The session ended.
    Closed(AcpError),
}

/// ACP client for one session.
pub struct AcpClient {
    inner: Arc<Inner>,
}

struct Inner {
    writer: Mutex<Box<dyn AsyncWrite + Send + Unpin>>,
    state: Mutex<State>,
    events: mpsc::Sender<ClientEvent>,
    reader: StdMutex<Option<JoinHandle<()>>>,
    timers: StdMutex<Vec<JoinHandle<()>>>,
}

struct State {
    next_id: i64,
    pending: HashMap<RpcId, oneshot::Sender<Result<Value, AcpError>>>,
    pending_methods: HashMap<RpcId, String>,
    session_id: Option<String>,
    turn_running: bool,
    cancel_waiting: bool,
    permissions: HashMap<Uuid, PendingPermission>,
    bad_lines: u32,
    closed: Option<AcpError>,
}

struct PendingPermission {
    rpc_id: RpcId,
    options: Vec<PermissionOption>,
}

impl Drop for AcpClient {
    fn drop(&mut self) {
        abort_background(&self.inner);
    }
}

/// Clears a prompt turn if the caller drops the `prompt()` future.
struct PromptGuard {
    inner: Arc<Inner>,
    id: Option<RpcId>,
    armed: bool,
}

impl PromptGuard {
    fn new(inner: Arc<Inner>) -> Self {
        Self {
            inner,
            id: None,
            armed: true,
        }
    }

    fn set_id(&mut self, id: RpcId) {
        self.id = Some(id);
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for PromptGuard {
    fn drop(&mut self) {
        if self.armed {
            cleanup_prompt(&self.inner, self.id.clone());
        }
    }
}

impl AcpClient {
    /// Runs `initialize` and then `session/new`. Notifications and permission
    /// requests arrive on the returned receiver, in read order.
    pub async fn connect<R, W>(
        reader: R,
        writer: W,
        cwd: &Path,
        options: AcpOptions,
    ) -> Result<(AcpClient, mpsc::Receiver<ClientEvent>), AcpError>
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let (events_tx, events_rx) = mpsc::channel(EVENT_CHANNEL_BOUND);
        let inner = Arc::new(Inner {
            writer: Mutex::new(Box::new(writer)),
            state: Mutex::new(State {
                next_id: 0,
                pending: HashMap::new(),
                pending_methods: HashMap::new(),
                session_id: None,
                turn_running: false,
                cancel_waiting: false,
                permissions: HashMap::new(),
                bad_lines: 0,
                closed: None,
            }),
            events: events_tx,
            reader: StdMutex::new(None),
            timers: StdMutex::new(Vec::new()),
        });

        let reader_inner = Arc::clone(&inner);
        let handle = tokio::spawn(async move {
            read_loop(reader, reader_inner).await;
        });
        if let Ok(mut slot) = inner.reader.lock() {
            *slot = Some(handle);
        }

        let client = AcpClient {
            inner: Arc::clone(&inner),
        };

        let init_params = json!({
            "protocolVersion": PROTOCOL_VERSION,
            "clientInfo": {
                "name": "colmena",
                "version": options.client_version,
            },
            "clientCapabilities": {
                "fs": {
                    "readTextFile": false,
                    "writeTextFile": false,
                },
                "terminal": false,
            },
        });
        let init_result = match tokio::time::timeout(
            options.init_timeout,
            client.request("initialize", init_params),
        )
        .await
        {
            Ok(result) => result?,
            Err(_) => {
                client.close(AcpError::Timeout).await;
                return Err(AcpError::Timeout);
            }
        };
        let parsed: InitializeResult = serde_json::from_value(init_result)
            .map_err(|e| AcpError::Io(format!("invalid initialize result: {e}")))?;
        if parsed.protocol_version != PROTOCOL_VERSION {
            let err = AcpError::UnsupportedVersion {
                agent: parsed.protocol_version,
            };
            client.close(err.clone()).await;
            return Err(err);
        }

        let cwd_str = cwd.to_string_lossy().into_owned();
        let new_params = json!({
            "cwd": cwd_str,
            "mcpServers": [],
        });
        let new_result = match tokio::time::timeout(
            SESSION_NEW_TIMEOUT,
            client.request("session/new", new_params),
        )
        .await
        {
            Ok(result) => result,
            Err(_) => {
                client.close(AcpError::Timeout).await;
                return Err(AcpError::Timeout);
            }
        };
        let new_result = match new_result {
            Ok(value) => value,
            Err(AcpError::Rpc { code }) if code == AUTH_REQUIRED => {
                client.close(AcpError::AuthRequired).await;
                return Err(AcpError::AuthRequired);
            }
            Err(err) => {
                client.close(err.clone()).await;
                return Err(err);
            }
        };
        let session: NewSessionResult = serde_json::from_value(new_result)
            .map_err(|e| AcpError::Io(format!("invalid session/new result: {e}")))?;
        client.inner.state.lock().await.session_id = Some(session.session_id);

        Ok((client, events_rx))
    }

    /// Sends one text prompt and waits for the agent's `stopReason`.
    pub async fn prompt(&self, text: &str) -> Result<StopReason, AcpError> {
        {
            let mut state = self.inner.state.lock().await;
            if let Some(err) = &state.closed {
                return Err(err.clone());
            }
            if state.turn_running {
                return Err(AcpError::Busy);
            }
            if state.session_id.is_none() {
                return Err(AcpError::Io("session is not ready".into()));
            }
            state.turn_running = true;
        }

        let mut guard = PromptGuard::new(Arc::clone(&self.inner));
        let result = self.prompt_turn(text, &mut guard).await;
        {
            let mut state = self.inner.state.lock().await;
            state.turn_running = false;
            state.cancel_waiting = false;
        }
        guard.disarm();
        result
    }

    async fn prompt_turn(
        &self,
        text: &str,
        guard: &mut PromptGuard,
    ) -> Result<StopReason, AcpError> {
        let session_id = {
            let state = self.inner.state.lock().await;
            match state.session_id.clone() {
                Some(id) => id,
                None => return Err(AcpError::Io("session is not ready".into())),
            }
        };
        let params = json!({
            "sessionId": session_id,
            "prompt": [{ "type": "text", "text": text }],
        });
        let value = self
            .request_tracked("session/prompt", params, Some(guard))
            .await?;
        let parsed: PromptResult = serde_json::from_value(value)
            .map_err(|e| AcpError::Io(format!("invalid session/prompt result: {e}")))?;
        Ok(parsed.stop_reason)
    }

    /// Cancels the running turn. With no turn running, this does nothing.
    pub async fn cancel(&self) -> Result<(), AcpError> {
        {
            let state = self.inner.state.lock().await;
            if let Some(err) = &state.closed {
                return Err(err.clone());
            }
            if !state.turn_running {
                return Ok(());
            }
        }
        cancel_turn(&self.inner).await
    }

    /// Answers a pending permission request with one of its options.
    pub async fn answer_permission(&self, request: Uuid, option_id: &str) -> Result<(), AcpError> {
        let pending = {
            let mut state = self.inner.state.lock().await;
            if let Some(err) = &state.closed {
                return Err(err.clone());
            }
            let Some(pending) = state.permissions.get(&request) else {
                return Err(AcpError::UnknownRequest);
            };
            if !pending.options.iter().any(|o| o.option_id == option_id) {
                return Err(AcpError::UnknownOption);
            }
            state.permissions.remove(&request)
        };
        let Some(pending) = pending else {
            return Err(AcpError::UnknownRequest);
        };
        write_inner(
            &self.inner,
            result_value(
                &pending.rpc_id,
                json!({ "outcome": { "outcome": "selected", "optionId": option_id } }),
            ),
        )
        .await?;
        emit(
            &self.inner,
            ClientEvent::PermissionClosed {
                request,
                outcome: PermissionOutcome::Selected {
                    option_id: option_id.to_owned(),
                },
            },
        );
        Ok(())
    }

    /// Agent session id from `session/new`. Empty until the handshake finishes.
    pub async fn session_id(&self) -> Option<String> {
        self.inner.state.lock().await.session_id.clone()
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, AcpError> {
        self.request_tracked(method, params, None).await
    }

    async fn request_tracked(
        &self,
        method: &str,
        params: Value,
        mut prompt_guard: Option<&mut PromptGuard>,
    ) -> Result<Value, AcpError> {
        let (id, rx) = {
            let mut state = self.inner.state.lock().await;
            if let Some(err) = &state.closed {
                return Err(err.clone());
            }
            let id_num = state.next_id;
            state.next_id = state.next_id.saturating_add(1);
            let id = RpcId::Number(id_num);
            let (tx, rx) = oneshot::channel();
            state.pending.insert(id.clone(), tx);
            state.pending_methods.insert(id.clone(), method.to_owned());
            if let Some(guard) = prompt_guard.as_mut() {
                guard.set_id(id);
            }
            (id_num, rx)
        };
        if let Err(err) = write_inner(&self.inner, request_value(id, method, params)).await {
            let mut state = self.inner.state.lock().await;
            state.pending.remove(&RpcId::Number(id));
            state.pending_methods.remove(&RpcId::Number(id));
            return Err(err);
        }
        match rx.await {
            Ok(result) => result,
            Err(_) => {
                let state = self.inner.state.lock().await;
                Err(state
                    .closed
                    .clone()
                    .unwrap_or(AcpError::AgentExited { code: None }))
            }
        }
    }

    async fn close(&self, err: AcpError) {
        close_inner(&self.inner, err).await;
    }
}

async fn cancel_turn(inner: &Arc<Inner>) -> Result<(), AcpError> {
    let session_id = {
        let state = inner.state.lock().await;
        if let Some(err) = &state.closed {
            return Err(err.clone());
        }
        if !state.turn_running {
            return Ok(());
        }
        state.session_id.clone()
    };
    let Some(session_id) = session_id else {
        return Ok(());
    };

    write_inner(
        inner,
        notification_value("session/cancel", json!({ "sessionId": session_id })),
    )
    .await?;
    answer_pending_cancelled(inner).await?;

    {
        let mut state = inner.state.lock().await;
        if state.turn_running {
            state.cancel_waiting = true;
        }
    }

    let timer_inner = Arc::clone(inner);
    spawn_timer(inner, async move {
        tokio::time::sleep(CANCEL_TIMEOUT).await;
        let still_waiting = {
            let state = timer_inner.state.lock().await;
            state.cancel_waiting && state.turn_running && state.closed.is_none()
        };
        if still_waiting {
            close_inner(&timer_inner, AcpError::CancelTimeout).await;
        }
    })
    .await;
    Ok(())
}

async fn answer_pending_cancelled(inner: &Inner) -> Result<(), AcpError> {
    let pending: Vec<(Uuid, PendingPermission)> = {
        let mut state = inner.state.lock().await;
        state.permissions.drain().collect()
    };
    for (request, perm) in pending {
        write_inner(
            inner,
            result_value(
                &perm.rpc_id,
                json!({ "outcome": { "outcome": "cancelled" } }),
            ),
        )
        .await?;
        emit(
            inner,
            ClientEvent::PermissionClosed {
                request,
                outcome: PermissionOutcome::Cancelled,
            },
        );
    }
    Ok(())
}

async fn write_inner(inner: &Inner, value: Value) -> Result<(), AcpError> {
    {
        let state = inner.state.lock().await;
        if let Some(err) = &state.closed {
            return Err(err.clone());
        }
    }
    let bytes = encode_line(&value).map_err(|e| AcpError::Io(e.to_string()))?;
    let write = async {
        let mut writer = inner.writer.lock().await;
        writer.write_all(&bytes).await?;
        writer.flush().await?;
        Ok::<(), std::io::Error>(())
    };
    match tokio::time::timeout(WRITE_TIMEOUT, write).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => {
            let err = AcpError::Io(e.to_string());
            close_inner(inner, err.clone()).await;
            Err(err)
        }
        Err(_) => {
            close_inner(inner, AcpError::WriteTimeout).await;
            Err(AcpError::WriteTimeout)
        }
    }
}

async fn close_inner(inner: &Inner, err: AcpError) {
    let pending = {
        let mut state = inner.state.lock().await;
        if state.closed.is_some() {
            return;
        }
        state.closed = Some(err.clone());
        state.turn_running = false;
        state.cancel_waiting = false;
        let pending: Vec<_> = state.pending.drain().map(|(_, tx)| tx).collect();
        state.permissions.clear();
        pending
    };
    for tx in pending {
        let _ = tx.send(Err(err.clone()));
    }
    emit(inner, ClientEvent::Closed(err));
    abort_timers(inner);
}

async fn read_loop<R: AsyncRead + Unpin>(reader: R, inner: Arc<Inner>) {
    let mut lines = LineReader::new(reader);
    loop {
        if inner.state.lock().await.closed.is_some() {
            return;
        }
        match lines.next_line().await {
            Ok(IncomingLine::Eof) => {
                close_inner(&inner, AcpError::AgentExited { code: None }).await;
                return;
            }
            Ok(IncomingLine::TooLong) => {
                close_inner(&inner, AcpError::LineTooLong).await;
                return;
            }
            Ok(IncomingLine::Bad) => {
                if count_bad_line(&inner).await {
                    return;
                }
            }
            Ok(IncomingLine::Text(text)) => match parse_rpc_line(&text) {
                Ok(message) => {
                    if handle_message(&inner, message).await {
                        return;
                    }
                }
                Err(_) => {
                    if count_bad_line(&inner).await {
                        return;
                    }
                }
            },
            Err(e) => {
                close_inner(&inner, AcpError::Io(e.to_string())).await;
                return;
            }
        }
    }
}

/// Returns true when the session closed because of too many bad lines.
async fn count_bad_line(inner: &Inner) -> bool {
    let mut state = inner.state.lock().await;
    state.bad_lines = state.bad_lines.saturating_add(1);
    let too_many = state.bad_lines >= MAX_BAD_LINES;
    drop(state);
    if too_many {
        close_inner(inner, AcpError::TooManyBadLines).await;
        true
    } else {
        false
    }
}

/// Returns true when the reader should stop.
async fn handle_message(inner: &Arc<Inner>, message: RpcMessage) -> bool {
    match message {
        RpcMessage::Response { id, outcome } => {
            let tx = {
                let mut state = inner.state.lock().await;
                let method = state.pending_methods.remove(&id);
                if method.as_deref() == Some("session/new") {
                    if let Ok(value) = &outcome {
                        if let Ok(session) =
                            serde_json::from_value::<NewSessionResult>(value.clone())
                        {
                            state.session_id = Some(session.session_id);
                        }
                    }
                }
                state.pending.remove(&id)
            };
            if let Some(tx) = tx {
                let mapped = match outcome {
                    Ok(value) => Ok(value),
                    Err(err) => Err(AcpError::Rpc { code: err.code }),
                };
                let _ = tx.send(mapped);
            }
            false
        }
        RpcMessage::Notification { method, params } => {
            if method == "session/update" {
                handle_update(inner, params).await;
            }
            false
        }
        RpcMessage::Request { id, method, params } => {
            if method == "session/request_permission" {
                handle_permission(inner, id, params).await;
            } else {
                let _ = write_inner(
                    inner,
                    error_value(&id, METHOD_NOT_FOUND, "Method not found"),
                )
                .await;
            }
            inner.state.lock().await.closed.is_some()
        }
    }
}

async fn handle_update(inner: &Inner, params: Value) {
    let Ok(note) = serde_json::from_value::<SessionNotification>(params) else {
        return;
    };
    let session_ok = {
        let state = inner.state.lock().await;
        state.session_id.as_deref() == Some(note.session_id.as_str())
    };
    if !session_ok {
        return;
    }
    emit(inner, ClientEvent::Update(note.update));
}

async fn handle_permission(inner: &Arc<Inner>, id: RpcId, params: Value) {
    let Ok(parsed) = parse_permission_params(&params) else {
        let _ = write_inner(inner, error_value(&id, INVALID_PARAMS, "Invalid params")).await;
        return;
    };

    let session_ok = {
        let state = inner.state.lock().await;
        state.session_id.as_deref() == Some(parsed.session_id.as_str())
    };
    if !session_ok {
        let _ = write_inner(inner, error_value(&id, INVALID_PARAMS, "Invalid params")).await;
        return;
    }

    let options: Vec<PermissionOption> = parsed
        .options
        .iter()
        .map(|o| PermissionOption {
            option_id: o.option_id.clone(),
            name: o.name.clone(),
            kind: o.kind,
        })
        .collect();

    let at_cap = inner.state.lock().await.permissions.len() >= MAX_PENDING_PERMISSIONS;
    if at_cap {
        apply_timeout_rule(inner, None, id, &options).await;
        return;
    }

    let request_id = Uuid::now_v7();
    {
        let mut state = inner.state.lock().await;
        state.permissions.insert(
            request_id,
            PendingPermission {
                rpc_id: id.clone(),
                options: options.clone(),
            },
        );
    }

    let event = PermissionRequest {
        request: request_id,
        tool_call_id: parsed.tool_call.tool_call_id,
        kind: parsed.tool_call.kind,
        title: parsed.tool_call.title,
        options: options.clone(),
    };
    emit(inner, ClientEvent::Permission(event));

    let timer_inner = Arc::clone(inner);
    spawn_timer(inner, async move {
        tokio::time::sleep(PERMISSION_TIMEOUT).await;
        let still = {
            let state = timer_inner.state.lock().await;
            state.permissions.contains_key(&request_id) && state.closed.is_none()
        };
        if still {
            apply_timeout_rule(&timer_inner, Some(request_id), id, &options).await;
        }
    })
    .await;
}

fn parse_permission_params(params: &Value) -> Result<RequestPermissionParams, ()> {
    let parsed = RequestPermissionParams::deserialize(params).map_err(|_| ())?;
    if parsed.options.is_empty() || parsed.options.len() > MAX_PERMISSION_OPTIONS {
        return Err(());
    }
    if parsed.tool_call.tool_call_id.is_empty() {
        return Err(());
    }
    if parsed.tool_call.title.len() > MAX_PERMISSION_FIELD {
        return Err(());
    }
    for option in &parsed.options {
        if option.option_id.len() > MAX_PERMISSION_FIELD || option.name.len() > MAX_PERMISSION_FIELD
        {
            return Err(());
        }
    }
    for option in params.get("options").and_then(Value::as_array).ok_or(())? {
        match option.get("kind") {
            Some(Value::String(_)) => {}
            _ => return Err(()),
        }
        if option.get("optionId").and_then(Value::as_str).is_none() {
            return Err(());
        }
        if option.get("name").and_then(Value::as_str).is_none() {
            return Err(());
        }
    }
    Ok(parsed)
}

/// Timeout or overflow rule: pick the first `reject_once`, otherwise cancel.
async fn apply_timeout_rule(
    inner: &Arc<Inner>,
    request: Option<Uuid>,
    id: RpcId,
    options: &[PermissionOption],
) {
    if let Some(request) = request {
        let taken = inner.state.lock().await.permissions.remove(&request);
        if taken.is_none() {
            return;
        }
    }

    if let Some(option) = options
        .iter()
        .find(|o| o.kind == PermissionOptionKind::RejectOnce)
    {
        let option_id = option.option_id.clone();
        let _ = write_inner(
            inner,
            result_value(
                &id,
                json!({ "outcome": { "outcome": "selected", "optionId": option_id } }),
            ),
        )
        .await;
        if let Some(request) = request {
            emit(
                inner,
                ClientEvent::PermissionClosed {
                    request,
                    outcome: PermissionOutcome::Selected { option_id },
                },
            );
        }
        return;
    }

    // Never auto-pick allow_* or reject_always. Cancel the turn instead.
    let _ = write_inner(
        inner,
        result_value(&id, json!({ "outcome": { "outcome": "cancelled" } })),
    )
    .await;
    if let Some(request) = request {
        emit(
            inner,
            ClientEvent::PermissionClosed {
                request,
                outcome: PermissionOutcome::Cancelled,
            },
        );
    }
    let _ = cancel_turn(inner).await;
}

fn emit(inner: &Inner, event: ClientEvent) {
    let _ = inner.events.try_send(event);
}

fn apply_prompt_cleanup(state: &mut State, id: Option<RpcId>) {
    state.turn_running = false;
    state.cancel_waiting = false;
    if let Some(id) = id {
        state.pending.remove(&id);
        state.pending_methods.remove(&id);
    }
}

fn cleanup_prompt(inner: &Arc<Inner>, id: Option<RpcId>) {
    if let Ok(mut state) = inner.state.try_lock() {
        apply_prompt_cleanup(&mut state, id);
        return;
    }
    let inner = Arc::clone(inner);
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn(async move {
            let mut state = inner.state.lock().await;
            apply_prompt_cleanup(&mut state, id);
        });
    }
}

fn abort_timers(inner: &Inner) {
    if let Ok(mut timers) = inner.timers.lock() {
        for handle in timers.drain(..) {
            handle.abort();
        }
    }
}

fn abort_background(inner: &Inner) {
    if let Ok(mut slot) = inner.reader.lock() {
        if let Some(handle) = slot.take() {
            handle.abort();
        }
    }
    abort_timers(inner);
}

async fn spawn_timer<F>(inner: &Arc<Inner>, fut: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    if inner.state.lock().await.closed.is_some() {
        return;
    }
    let handle = tokio::spawn(fut);
    match inner.timers.lock() {
        Ok(mut timers) => {
            timers.retain(|timer| !timer.is_finished());
            timers.push(handle);
        }
        Err(_) => {
            handle.abort();
            return;
        }
    }
    if inner.state.lock().await.closed.is_some() {
        abort_timers(inner);
    }
}

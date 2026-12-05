use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::util::MatchDispatch;
use agent_client_protocol::v1::schema::{
    AgentCapabilities, CancelNotification, CloseSessionRequest, ContentBlock, ContentChunk,
    InitializeRequest, PermissionOption, PermissionOptionId, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, SelectedPermissionOutcome, SessionId,
    SessionNotification, SessionUpdate,
};
use agent_client_protocol::v1::{
    ActiveSession, ConnectionTo, Responder as V1Responder, SessionMessage,
};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Agent, Client};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::db::{self, SessionRow, UiMessage};

const PERMISSION_TIMEOUT: Duration = Duration::from_secs(300);
const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GooseStatus {
    pub available: bool,
    pub executable_path: Option<String>,
    pub version: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub session_id: String,
    pub label: String,
    pub workspace: String,
    pub goose_session_id: Option<String>,
    pub state: String,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AgentCapabilitiesSnapshot {
    pub load_session: bool,
    pub resume: bool,
    pub close: bool,
}

impl From<&AgentCapabilities> for AgentCapabilitiesSnapshot {
    fn from(capabilities: &AgentCapabilities) -> Self {
        Self {
            load_session: capabilities.load_session,
            resume: capabilities.session_capabilities.resume.is_some(),
            close: capabilities.session_capabilities.close.is_some(),
        }
    }
}

pub struct AgentConnection {
    pub connection: ConnectionTo<Agent>,
    pub driver: JoinHandle<Result<(), agent_client_protocol::Error>>,
    pub capabilities: AgentCapabilitiesSnapshot,
}

pub struct ManagedSession {
    pub goose_session_id: Option<SessionId>,
    pub active: Option<ActiveSession<'static, Agent>>,
}

struct PendingPermission {
    session_id: String,
    options: Vec<PermissionOption>,
    responder: V1Responder<RequestPermissionResponse>,
}

struct RunningPrompt {
    session_id: String,
    cancel_tx: mpsc::UnboundedSender<()>,
}

#[derive(Default)]
pub struct AppState {
    db: std::sync::OnceLock<SqlitePool>,
    connection: Mutex<Option<AgentConnection>>,
    sessions: Mutex<HashMap<String, ManagedSession>>,
    pending_permissions: Mutex<HashMap<String, PendingPermission>>,
    running: Mutex<Option<RunningPrompt>>,
    shutting_down: AtomicBool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StreamEvent<'a> {
    session_id: &'a str,
    text: &'a str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionEvent<'a> {
    session_id: &'a str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorEvent<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    session_id: Option<&'a str>,
    message: &'a str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentUpdateEvent<'a> {
    session_id: &'a str,
    update: &'a serde_json::Value,
}

#[derive(Clone, Serialize)]
struct SessionUpdatedEvent<'a> {
    session: &'a SessionSummary,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl AppState {
    pub fn init_db(&self, pool: SqlitePool) -> Result<(), String> {
        self.db
            .set(pool)
            .map_err(|_| "Miyori's database was already initialized".to_string())
    }

    fn db(&self) -> Result<&SqlitePool, String> {
        self.db
            .get()
            .ok_or_else(|| "Miyori's database is not available".to_string())
    }

    fn running_session_id(&self) -> Option<String> {
        lock(&self.running)
            .as_ref()
            .map(|running| running.session_id.clone())
    }

    fn local_session_for_goose(&self, goose_session_id: &str) -> Option<String> {
        lock(&self.sessions).iter().find_map(|(local_id, managed)| {
            managed
                .goose_session_id
                .as_ref()
                .is_some_and(|id| id.to_string() == goose_session_id)
                .then(|| local_id.clone())
        })
    }

    pub fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);

        let pending: Vec<(String, PendingPermission)> =
            lock(&self.pending_permissions).drain().collect();
        for (_, pending) in pending {
            let _ = pending.responder.respond(RequestPermissionResponse::new(
                RequestPermissionOutcome::Cancelled,
            ));
        }

        let connection = lock(&self.connection).take();
        if let Some(connection) = connection {
            connection.driver.abort();
        }

        lock(&self.sessions).clear();
        lock(&self.running).take();
    }
}

pub fn detect_goose() -> GooseStatus {
    match find_goose_binary() {
        Ok((path, version)) => GooseStatus {
            available: true,
            executable_path: Some(path.to_string_lossy().into_owned()),
            version: Some(version),
            message: "Goose CLI detected".to_string(),
        },
        Err(message) => GooseStatus {
            available: false,
            executable_path: None,
            version: None,
            message,
        },
    }
}

fn find_goose_binary() -> Result<(PathBuf, String), String> {
    let mut candidates = Vec::new();
    if let Some(configured) = std::env::var_os("GOOSE_BINARY") {
        candidates.push(PathBuf::from(configured));
    }

    if let Some(path_value) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path_value) {
            candidates.push(directory.join("goose"));
        }
    }

    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(&home).join(".local/bin/goose"));
        candidates.push(PathBuf::from(&home).join(".cargo/bin/goose"));
    }

    // GUI-launched macOS apps often inherit a shorter PATH than Terminal.
    candidates.push(PathBuf::from("/opt/homebrew/bin/goose"));
    candidates.push(PathBuf::from("/usr/local/bin/goose"));

    let mut checked = std::collections::HashSet::new();
    for candidate in candidates {
        if !checked.insert(candidate.clone()) || !candidate.is_file() {
            continue;
        }

        let output = Command::new(&candidate).arg("--version").output();
        if let Ok(output) = output
            && output.status.success()
        {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let version = if stdout.is_empty() { stderr } else { stdout };
            return Ok((
                candidate,
                if version.is_empty() {
                    "Goose CLI".into()
                } else {
                    version
                },
            ));
        }
    }

    Err(
        "Goose was not found. Install the Goose CLI, reopen Miyori, or set GOOSE_BINARY to the absolute path of the Goose executable."
            .to_string(),
    )
}

pub fn validate_prompt(prompt: &str) -> Result<String, String> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("Write a message before sending it to Goose".to_string());
    }
    if prompt.chars().count() > 32_000 {
        return Err("This first prototype limits prompts to 32,000 characters".to_string());
    }
    Ok(prompt.to_string())
}

pub fn validate_workspace(value: &str) -> Result<PathBuf, String> {
    let path = Path::new(value.trim());
    if !path.is_absolute() {
        return Err("Choose an absolute working-folder path".to_string());
    }
    if !path.exists() {
        return Err("The selected working folder does not exist".to_string());
    }
    if !path.is_dir() {
        return Err("The selected working folder is not a directory".to_string());
    }
    Ok(path.to_path_buf())
}

fn validate_session_id(value: &str) -> Result<String, String> {
    let id = value.trim();
    if id.is_empty() {
        return Err("A session ID is required".to_string());
    }
    Ok(id.to_string())
}

fn session_title(workspace: &Path) -> String {
    workspace
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| workspace.to_string_lossy().into_owned())
}

fn session_summary(row: SessionRow, state: &str) -> SessionSummary {
    SessionSummary {
        session_id: row.id,
        label: row.title,
        workspace: row.workspace,
        goose_session_id: row.goose_session_id,
        state: state.to_string(),
        error: row.last_error,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn session_state(row: &SessionRow, running_id: Option<&str>) -> &'static str {
    if running_id == Some(row.id.as_str()) {
        "running"
    } else if row.last_error.is_some() {
        "error"
    } else {
        "idle"
    }
}

fn emit_stream(app: &AppHandle, session_id: &str, text: &str) {
    let _ = app.emit("miyori:stream", StreamEvent { session_id, text });
}

fn emit_session_event(app: &AppHandle, event: &str, session_id: &str) {
    let _ = app.emit(event, SessionEvent { session_id });
}

fn emit_error(app: &AppHandle, session_id: Option<&str>, message: &str) {
    let _ = app.emit(
        "miyori:error",
        ErrorEvent {
            session_id,
            message,
        },
    );
}

fn emit_agent_update(app: &AppHandle, session_id: &str, update: &serde_json::Value) {
    let _ = app.emit(
        "miyori:agent-update",
        AgentUpdateEvent { session_id, update },
    );
}

async fn emit_session_updated(app: &AppHandle, state: &AppState, session_id: &str) {
    let running_id = state.running_session_id();
    let Ok(pool) = state.db() else {
        return;
    };
    if let Ok(Some(row)) = db::get_session(pool, session_id).await {
        let state_name = session_state(&row, running_id.as_deref()).to_string();
        let summary = session_summary(row, &state_name);
        let _ = app.emit(
            "miyori:session-updated",
            SessionUpdatedEvent { session: &summary },
        );
    }
}

pub async fn create_session(
    app: AppHandle,
    state: Arc<AppState>,
    workspace: String,
) -> Result<SessionSummary, String> {
    let workspace_path = validate_workspace(&workspace)?;
    let session_id = db::new_id("session");
    let created_at = db::now_ms();
    let row = SessionRow {
        id: session_id.clone(),
        workspace: workspace_path.to_string_lossy().into_owned(),
        goose_session_id: None,
        title: session_title(&workspace_path),
        created_at,
        updated_at: created_at,
        last_error: None,
    };

    db::insert_session(state.db()?, &row).await?;
    emit_session_updated(&app, &state, &row.id).await;
    Ok(session_summary(row, "idle"))
}

pub async fn list_sessions(state: Arc<AppState>) -> Result<Vec<SessionSummary>, String> {
    let running_id = state.running_session_id();
    let rows = db::list_sessions(state.db()?).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let state_name = session_state(&row, running_id.as_deref()).to_string();
            session_summary(row, &state_name)
        })
        .collect())
}

pub async fn get_messages(
    state: Arc<AppState>,
    session_id: String,
) -> Result<Vec<UiMessage>, String> {
    let session_id = validate_session_id(&session_id)?;
    if db::get_session(state.db()?, &session_id).await?.is_none() {
        return Err("That session no longer exists".to_string());
    }
    db::list_messages(state.db()?, &session_id).await
}

pub async fn select_session(
    state: Arc<AppState>,
    session_id: String,
) -> Result<SessionSummary, String> {
    let session_id = validate_session_id(&session_id)?;
    let row = db::get_session(state.db()?, &session_id)
        .await?
        .ok_or_else(|| "That session no longer exists".to_string())?;
    let state_name = session_state(&row, state.running_session_id().as_deref()).to_string();
    Ok(session_summary(row, &state_name))
}

pub async fn close_session(
    app: AppHandle,
    state: Arc<AppState>,
    session_id: String,
) -> Result<(), String> {
    let session_id = validate_session_id(&session_id)?;
    if state.running_session_id().as_deref() == Some(session_id.as_str()) {
        return Err("Stop the active response before closing this session".to_string());
    }

    let row = db::get_session(state.db()?, &session_id)
        .await?
        .ok_or_else(|| "That session no longer exists".to_string())?;

    let (connection, capabilities) = {
        let guard = lock(&state.connection);
        match guard.as_ref() {
            Some(connection) => (Some(connection.connection.clone()), connection.capabilities),
            None => (None, AgentCapabilitiesSnapshot::default()),
        }
    };

    if let (Some(connection), Some(goose_session_id)) = (connection, &row.goose_session_id)
        && capabilities.close
    {
        connection
            .send_request_to(
                Agent,
                CloseSessionRequest::new(SessionId::new(goose_session_id.clone())),
            )
            .block_task()
            .await
            .map_err(|error| format!("Could not close the Goose session: {error}"))?;
    }

    let pending_ids: Vec<String> = lock(&state.pending_permissions)
        .iter()
        .filter(|(_, pending)| pending.session_id == session_id)
        .map(|(id, _)| id.clone())
        .collect();
    for request_id in pending_ids {
        let _ = answer_pending(&state, &request_id, RequestPermissionOutcome::Cancelled);
    }

    lock(&state.sessions).remove(&session_id);

    db::delete_session(state.db()?, &session_id).await?;
    emit_session_updated(&app, &state, &session_id).await;
    Ok(())
}

pub async fn run_prompt(
    app: AppHandle,
    state: Arc<AppState>,
    session_id: String,
    prompt: String,
) -> Result<(), String> {
    let session_id = validate_session_id(&session_id)?;
    let prompt = validate_prompt(&prompt)?;
    let row = db::get_session(state.db()?, &session_id)
        .await?
        .ok_or_else(|| "That session no longer exists".to_string())?;

    let (cancel_tx, cancel_rx) = mpsc::unbounded_channel();
    {
        let mut running = lock(&state.running);
        if running.is_some() {
            return Err("A Miyori request is already running".to_string());
        }
        *running = Some(RunningPrompt {
            session_id: session_id.clone(),
            cancel_tx,
        });
    }

    let result = run_prompt_inner(app, state.clone(), row, prompt, cancel_rx).await;
    lock(&state.running).take();
    result
}

async fn run_prompt_inner(
    app: AppHandle,
    state: Arc<AppState>,
    row: SessionRow,
    prompt: String,
    mut cancel_rx: mpsc::UnboundedReceiver<()>,
) -> Result<(), String> {
    let session_id = row.id.clone();
    let workspace = validate_workspace(&row.workspace)?;
    let pool = state.db()?;

    db::insert_message(pool, &db::new_id("message"), &session_id, "user", &prompt).await?;
    db::set_session_error(pool, &session_id, None).await?;
    emit_session_updated(&app, &state, &session_id).await;

    let connection = ensure_agent_connection(app.clone(), state.clone()).await?;
    let capabilities = {
        let guard = lock(&state.connection);
        guard
            .as_ref()
            .map(|connection| connection.capabilities)
            .unwrap_or_default()
    };

    let existing_session = {
        let mut sessions = lock(&state.sessions);
        let managed = sessions
            .entry(session_id.clone())
            .or_insert_with(|| ManagedSession {
                goose_session_id: row.goose_session_id.clone().map(SessionId::new),
                active: None,
            });
        managed.active.take().map(|active| {
            (
                managed
                    .goose_session_id
                    .clone()
                    .unwrap_or_else(|| SessionId::new(active.session_id().to_string())),
                active,
            )
        })
    };

    let (goose_session_id, mut active_session) = match existing_session {
        Some(existing) => existing,
        None => {
            let (goose_id, session) = open_acp_session(
                connection.clone(),
                &workspace,
                row.goose_session_id.as_deref(),
                capabilities,
            )
            .await?;
            db::set_goose_session_id(pool, &session_id, &goose_id.to_string()).await?;
            {
                let mut sessions = lock(&state.sessions);
                let managed =
                    sessions
                        .entry(session_id.clone())
                        .or_insert_with(|| ManagedSession {
                            goose_session_id: None,
                            active: None,
                        });
                managed.goose_session_id = Some(goose_id.clone());
            }
            (goose_id, session)
        }
    };

    active_session
        .send_prompt(prompt)
        .map_err(|error| format!("Could not send the prompt to Goose: {error}"))?;

    let mut assistant_text = String::new();
    let mut prompt_error: Option<String> = None;
    let mut cancelled = false;

    loop {
        tokio::select! {
            update = active_session.read_update() => {
                match update.map_err(|error| format!("Goose ACP stream failed: {error}"))? {
                    SessionMessage::Message(dispatch) => {
                        let event_app = app.clone();
                        let event_session_id = session_id.clone();
                        let raw_dispatch = dispatch.into_raw();
                        if let agent_client_protocol::Dispatch::Notification(message) = &raw_dispatch
                            && let Ok(notification) =
                                serde_json::from_value::<SessionNotification>(message.params.clone())
                            && let SessionUpdate::AgentMessageChunk(ContentChunk {
                                content: ContentBlock::Text(text),
                                ..
                            }) = &notification.update
                        {
                            assistant_text.push_str(&text.text);
                        }
                        MatchDispatch::new(raw_dispatch)
                            .if_notification(async move |notification: SessionNotification| {
                                match &notification.update {
                                    SessionUpdate::AgentMessageChunk(ContentChunk {
                                        content: ContentBlock::Text(text),
                                        ..
                                    }) => {
                                        emit_stream(&event_app, &event_session_id, &text.text);
                                    }
                                    other => {
                                        let payload = serde_json::to_value(other)
                                            .unwrap_or(serde_json::Value::Null);
                                        emit_agent_update(&event_app, &event_session_id, &payload);
                                    }
                                }
                                Ok(())
                            })
                            .await
                            .otherwise_ignore()
                            .map_err(|error| format!("Goose ACP update failed: {error}"))?;
                    }
                    SessionMessage::PromptResponse(response) => {
                        if let Err(error) = response {
                            prompt_error = Some(format!("Goose ACP prompt failed: {error}"));
                        }
                        break;
                    }
                    other => {
                        let summary = match other {
                            SessionMessage::Message(_) => "message",
                            SessionMessage::PromptResponse(_) => "prompt_response",
                            _ => "unsupported_session_message",
                        };
                        let payload = serde_json::json!({ "kind": summary });
                        emit_agent_update(&app, &session_id, &payload);
                    }
                }
            }
            cancellation = cancel_rx.recv() => {
                if cancellation.is_some() {
                    cancelled = true;
                    break;
                }
            }
        }
    }

    if lock(&state.connection).is_some() {
        let mut sessions = lock(&state.sessions);
        let managed = sessions
            .entry(session_id.clone())
            .or_insert_with(|| ManagedSession {
                goose_session_id: Some(goose_session_id.clone()),
                active: None,
            });
        managed.goose_session_id = Some(goose_session_id);
        managed.active = Some(active_session);
    }

    if !assistant_text.trim().is_empty() {
        db::insert_message(
            pool,
            &db::new_id("message"),
            &session_id,
            "assistant",
            assistant_text.trim_end(),
        )
        .await?;
    }

    if let Some(message) = prompt_error {
        db::set_session_error(pool, &session_id, Some(&message)).await?;
        emit_session_updated(&app, &state, &session_id).await;
        emit_error(&app, Some(&session_id), &message);
        return Err(message);
    }

    db::set_session_error(pool, &session_id, None).await?;
    emit_session_updated(&app, &state, &session_id).await;

    if cancelled {
        emit_session_event(&app, "miyori:cancelled", &session_id);
    } else {
        emit_session_event(&app, "miyori:finished", &session_id);
    }

    Ok(())
}

async fn ensure_agent_connection(
    app: AppHandle,
    state: Arc<AppState>,
) -> Result<ConnectionTo<Agent>, String> {
    if let Some(connection) = lock(&state.connection)
        .as_ref()
        .map(|connection| connection.connection.clone())
    {
        return Ok(connection);
    }

    let (goose_path, _) = find_goose_binary()?;
    let (ready_tx, ready_rx) =
        oneshot::channel::<(ConnectionTo<Agent>, AgentCapabilitiesSnapshot)>();

    let permission_app = app.clone();
    let permission_state = state.clone();
    let agent = AcpAgent::new(AcpAgentConfig::new(goose_path).arg("acp"));
    let driver = tokio::spawn(async move {
        Client
            .v1()
            .name("miyori-desktop")
            .on_receive_request(
                async move |request: RequestPermissionRequest, responder, _connection| {
                    handle_permission_request(
                        permission_app.clone(),
                        permission_state.clone(),
                        request,
                        responder,
                    )
                    .await
                },
                agent_client_protocol::on_receive_request!(),
            )
            .connect_with(agent, async move |connection| {
                let initialize_response = connection
                    .send_request(InitializeRequest::new(ProtocolVersion::V1))
                    .block_task()
                    .await?;
                let capabilities =
                    AgentCapabilitiesSnapshot::from(&initialize_response.agent_capabilities);
                ready_tx
                    .send((connection.clone(), capabilities))
                    .map_err(|_| agent_client_protocol::Error::internal_error())?;

                // Keep the single Goose process and ACP connection alive until
                // the child closes its side or Miyori aborts the driver.
                connection.incoming_closed().await;
                Ok(())
            })
            .await
    });

    let (connection, capabilities) = match tokio::time::timeout(INITIALIZE_TIMEOUT, ready_rx).await
    {
        Ok(Ok(ready)) => ready,
        Ok(Err(_)) => {
            driver.abort();
            return Err("Goose ACP closed before initialization completed".to_string());
        }
        Err(_) => {
            driver.abort();
            return Err("Timed out while initializing Goose ACP".to_string());
        }
    };

    {
        let mut current = lock(&state.connection);
        if let Some(existing) = current.as_ref() {
            driver.abort();
            return Ok(existing.connection.clone());
        }
        *current = Some(AgentConnection {
            connection: connection.clone(),
            driver,
            capabilities,
        });
    }

    spawn_connection_watcher(app, state, connection.clone());
    Ok(connection)
}

fn spawn_connection_watcher(app: AppHandle, state: Arc<AppState>, connection: ConnectionTo<Agent>) {
    tokio::spawn(async move {
        let termination = connection.terminated().await;
        if state.shutting_down.load(Ordering::SeqCst) {
            return;
        }

        lock(&state.connection).take();
        lock(&state.sessions).clear();

        let pending: Vec<(String, PendingPermission)> =
            lock(&state.pending_permissions).drain().collect();
        for (_, pending) in pending {
            let _ = pending.responder.respond(RequestPermissionResponse::new(
                RequestPermissionOutcome::Cancelled,
            ));
        }

        let running_id = lock(&state.running)
            .take()
            .map(|running| running.session_id);
        let message = format!("Goose ACP connection ended: {termination:?}");
        emit_error(&app, running_id.as_deref(), &message);

        if let Some(session_id) = running_id
            && let Ok(pool) = state.db()
        {
            let _ = db::set_session_error(pool, &session_id, Some(&message)).await;
            emit_session_updated(&app, &state, &session_id).await;
        }
    });
}

async fn open_acp_session(
    connection: ConnectionTo<Agent>,
    workspace: &Path,
    stored_goose_session_id: Option<&str>,
    capabilities: AgentCapabilitiesSnapshot,
) -> Result<(SessionId, ActiveSession<'static, Agent>), String> {
    if let Some(goose_session_id) = stored_goose_session_id {
        if capabilities.load_session {
            let setup = connection
                .load_session(SessionId::new(goose_session_id), workspace)
                .block_task()
                .start_session()
                .await
                .map_err(|error| format!("Could not load the Goose session: {error}"))?;
            return Ok((SessionId::new(goose_session_id), setup.session));
        }

        if capabilities.resume {
            let setup = connection
                .resume_session(SessionId::new(goose_session_id), workspace)
                .block_task()
                .start_session()
                .await
                .map_err(|error| format!("Could not resume the Goose session: {error}"))?;
            return Ok((SessionId::new(goose_session_id), setup.session));
        }

        // Goose did not advertise stable v1 `session/load` or
        // `session/resume`. Miyori keeps the ACP session alive for the app
        // lifetime, but after a process restart it must create a fresh Goose
        // session. The local UI transcript remains intact in SQLite.
    }

    let setup = connection
        .build_session(workspace)
        .block_task()
        .start_session()
        .await
        .map_err(|error| format!("Could not start a Goose session: {error}"))?;
    let session_id = setup.session.session_id().clone();
    Ok((session_id, setup.session))
}

async fn handle_permission_request(
    app: AppHandle,
    state: Arc<AppState>,
    request: RequestPermissionRequest,
    responder: V1Responder<RequestPermissionResponse>,
) -> Result<(), agent_client_protocol::Error> {
    let request_id = responder.id().to_string();
    let session_id = state
        .local_session_for_goose(&request.session_id.to_string())
        .or_else(|| state.running_session_id())
        .unwrap_or_default();

    let pending = PendingPermission {
        session_id: session_id.clone(),
        options: request.options.clone(),
        responder,
    };
    lock(&state.pending_permissions).insert(request_id.clone(), pending);

    let payload = serde_json::json!({
        "sessionId": session_id,
        "requestId": request_id,
        "request": request,
    });
    let _ = app.emit("miyori:permission-required", payload);

    let timeout_app = app.clone();
    let timeout_state = state.clone();
    let timeout_request_id = request_id;
    let timeout_session_id = session_id;
    tokio::spawn(async move {
        tokio::time::sleep(PERMISSION_TIMEOUT).await;
        if lock(&timeout_state.pending_permissions).contains_key(&timeout_request_id) {
            let _ = answer_pending(
                &timeout_state,
                &timeout_request_id,
                RequestPermissionOutcome::Cancelled,
            );
            emit_error(
                &timeout_app,
                Some(&timeout_session_id),
                "Permission request timed out. Goose was not allowed to continue.",
            );
        }
    });

    Ok(())
}

fn permission_outcome_for_option(
    options: &[PermissionOption],
    option_id: &str,
) -> Option<RequestPermissionOutcome> {
    let is_known = options
        .iter()
        .any(|option| option.option_id.to_string() == option_id);
    is_known.then(|| {
        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(PermissionOptionId::new(
            option_id,
        )))
    })
}

fn answer_pending(
    state: &AppState,
    request_id: &str,
    outcome: RequestPermissionOutcome,
) -> Result<(), String> {
    let pending = lock(&state.pending_permissions)
        .remove(request_id)
        .ok_or_else(|| "That permission request is no longer pending".to_string())?;
    pending
        .responder
        .respond(RequestPermissionResponse::new(outcome))
        .map_err(|error| format!("Could not answer the permission request: {error}"))
}

pub fn resolve_permission(
    state: Arc<AppState>,
    request_id: String,
    option_id: String,
) -> Result<(), String> {
    let request_id = validate_session_id(&request_id)?;
    let option_id = option_id.trim();
    if option_id.is_empty() {
        return Err("Choose a permission option before responding".to_string());
    }

    let options = lock(&state.pending_permissions)
        .get(&request_id)
        .map(|pending| pending.options.clone())
        .ok_or_else(|| "That permission request is no longer pending".to_string())?;
    let outcome = permission_outcome_for_option(&options, option_id)
        .ok_or_else(|| "That option was not offered by Goose".to_string())?;
    answer_pending(&state, &request_id, outcome)
}

pub fn cancel_prompt(state: Arc<AppState>) -> Result<bool, String> {
    let running = lock(&state.running)
        .as_ref()
        .map(|running| (running.session_id.clone(), running.cancel_tx.clone()));
    let Some((session_id, cancel_tx)) = running else {
        return Ok(false);
    };

    let pending_ids: Vec<String> = lock(&state.pending_permissions)
        .iter()
        .filter(|(_, pending)| pending.session_id == session_id)
        .map(|(request_id, _)| request_id.clone())
        .collect();
    for request_id in pending_ids {
        let _ = answer_pending(&state, &request_id, RequestPermissionOutcome::Cancelled);
    }

    if let (Some(connection), Some(goose_session_id)) = (
        lock(&state.connection)
            .as_ref()
            .map(|connection| connection.connection.clone()),
        lock(&state.sessions)
            .get(&session_id)
            .and_then(|managed| managed.goose_session_id.clone()),
    ) {
        let _ = connection.send_notification_to(Agent, CancelNotification::new(goose_session_id));
    }

    let _ = cancel_tx.send(());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol::v1::schema::PermissionOptionKind;

    fn permission_options() -> Vec<PermissionOption> {
        vec![
            PermissionOption::new("allow-once", "Allow once", PermissionOptionKind::AllowOnce),
            PermissionOption::new("reject-once", "Reject", PermissionOptionKind::RejectOnce),
        ]
    }

    #[test]
    fn rejects_empty_prompts() {
        assert!(validate_prompt("  \n ").is_err());
    }

    #[test]
    fn trims_valid_prompts() {
        assert_eq!(validate_prompt("  hello  ").unwrap(), "hello");
    }

    #[test]
    fn rejects_relative_workspaces() {
        assert!(validate_workspace("relative/path").is_err());
    }

    #[test]
    fn accepts_an_existing_absolute_directory() {
        let path = std::env::temp_dir();
        assert_eq!(validate_workspace(path.to_str().unwrap()).unwrap(), path);
    }

    #[test]
    fn rejects_empty_session_ids() {
        assert!(validate_session_id("  ").is_err());
    }

    #[test]
    fn selects_only_offered_permission_options() {
        let options = permission_options();
        assert_eq!(
            permission_outcome_for_option(&options, "allow-once"),
            Some(RequestPermissionOutcome::Selected(
                SelectedPermissionOutcome::new(PermissionOptionId::new("allow-once"))
            ))
        );
        assert!(permission_outcome_for_option(&options, "unknown").is_none());
    }

    #[test]
    fn timeout_uses_cancelled_outcome() {
        let options = permission_options();
        assert_eq!(
            permission_outcome_for_option(&options, "reject-once"),
            Some(RequestPermissionOutcome::Selected(
                SelectedPermissionOutcome::new(PermissionOptionId::new("reject-once"))
            ))
        );
        assert_eq!(
            RequestPermissionOutcome::Cancelled,
            RequestPermissionOutcome::Cancelled
        );
    }

    #[test]
    fn session_title_uses_workspace_name() {
        assert_eq!(session_title(Path::new("/tmp/miyori-demo")), "miyori-demo");
    }
}

// ---------------------------------------------------------------------------
// Local companion profile metadata
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct CompanionProfile {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub personality: String,
    pub tags: String,
    pub avatar_path: Option<String>,
    pub voice_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionProfileInput {
    pub name: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub tags: String,
    #[serde(default)]
    pub avatar_path: Option<String>,
    #[serde(default)]
    pub voice_id: Option<String>,
}

fn bounded_profile_text(
    label: &str,
    value: String,
    max_chars: usize,
    required: bool,
) -> Result<String, String> {
    let value = value.trim().to_string();
    if required && value.is_empty() {
        return Err(format!("{label} is required"));
    }
    if value.chars().count() > max_chars {
        return Err(format!("{label} must be {max_chars} characters or fewer"));
    }
    Ok(value)
}

fn validate_companion_profile(
    input: CompanionProfileInput,
) -> Result<CompanionProfileInput, String> {
    Ok(CompanionProfileInput {
        name: bounded_profile_text("Name", input.name, 48, true)?,
        tagline: bounded_profile_text("Tagline", input.tagline, 120, false)?,
        description: bounded_profile_text("Description", input.description, 1200, false)?,
        personality: bounded_profile_text("Personality", input.personality, 2000, false)?,
        tags: bounded_profile_text("Tags", input.tags, 300, false)?,
        avatar_path: input
            .avatar_path
            .map(|value| bounded_profile_text("Avatar path", value, 1024, false))
            .transpose()?
            .filter(|value| !value.is_empty()),
        voice_id: input
            .voice_id
            .map(|value| bounded_profile_text("Voice ID", value, 128, false))
            .transpose()?
            .filter(|value| !value.is_empty()),
    })
}

async fn get_companion_profile(
    pool: &SqlitePool,
    profile_id: &str,
) -> Result<Option<CompanionProfile>, String> {
    sqlx::query_as::<_, CompanionProfile>(
        "SELECT id, name, tagline, description, personality, tags, avatar_path, voice_id,
                created_at, updated_at
         FROM companion_profiles WHERE id = ?",
    )
    .bind(profile_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| format!("Could not load the companion profile: {error}"))
}

pub async fn list_companion_profiles(
    state: Arc<AppState>,
) -> Result<Vec<CompanionProfile>, String> {
    sqlx::query_as::<_, CompanionProfile>(
        "SELECT id, name, tagline, description, personality, tags, avatar_path, voice_id,
                created_at, updated_at
         FROM companion_profiles
         ORDER BY updated_at DESC, name COLLATE NOCASE ASC, id ASC",
    )
    .fetch_all(state.db()?)
    .await
    .map_err(|error| format!("Could not list companion profiles: {error}"))
}

pub async fn create_companion_profile(
    state: Arc<AppState>,
    input: CompanionProfileInput,
) -> Result<CompanionProfile, String> {
    let input = validate_companion_profile(input)?;
    let id = db::new_id("companion");
    let now = db::now_ms();
    let pool = state.db()?;

    sqlx::query(
        "INSERT INTO companion_profiles
            (id, name, tagline, description, personality, tags, avatar_path, voice_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&input.name)
    .bind(&input.tagline)
    .bind(&input.description)
    .bind(&input.personality)
    .bind(&input.tags)
    .bind(&input.avatar_path)
    .bind(&input.voice_id)
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not save the companion profile: {error}"))?;

    get_companion_profile(pool, &id)
        .await?
        .ok_or_else(|| "The companion profile was saved but could not be loaded".to_string())
}

pub async fn update_companion_profile(
    state: Arc<AppState>,
    profile_id: String,
    input: CompanionProfileInput,
) -> Result<CompanionProfile, String> {
    let profile_id = validate_session_id(&profile_id)?;
    let input = validate_companion_profile(input)?;
    let pool = state.db()?;

    let result = sqlx::query(
        "UPDATE companion_profiles
         SET name = ?, tagline = ?, description = ?, personality = ?, tags = ?,
             avatar_path = ?, voice_id = ?, updated_at = ?
         WHERE id = ?",
    )
    .bind(&input.name)
    .bind(&input.tagline)
    .bind(&input.description)
    .bind(&input.personality)
    .bind(&input.tags)
    .bind(&input.avatar_path)
    .bind(&input.voice_id)
    .bind(db::now_ms())
    .bind(&profile_id)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not update the companion profile: {error}"))?;

    if result.rows_affected() == 0 {
        return Err("That companion profile no longer exists".to_string());
    }

    get_companion_profile(pool, &profile_id)
        .await?
        .ok_or_else(|| "The updated companion profile could not be loaded".to_string())
}

pub async fn delete_companion_profile(
    state: Arc<AppState>,
    profile_id: String,
) -> Result<(), String> {
    let profile_id = validate_session_id(&profile_id)?;
    let result = sqlx::query("DELETE FROM companion_profiles WHERE id = ?")
        .bind(&profile_id)
        .execute(state.db()?)
        .await
        .map_err(|error| format!("Could not delete the companion profile: {error}"))?;

    if result.rows_affected() == 0 {
        return Err("That companion profile no longer exists".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod companion_profile_tests {
    use super::*;

    fn sample_input() -> CompanionProfileInput {
        CompanionProfileInput {
            name: "  Miyori  ".to_string(),
            tagline: "A calm coding companion".to_string(),
            description: "A desktop companion profile".to_string(),
            personality: "Thoughtful, precise, and curious".to_string(),
            tags: "coding, calm".to_string(),
            avatar_path: None,
            voice_id: None,
        }
    }

    #[test]
    fn companion_profile_validation_trims_text_and_keeps_optional_assets_empty() {
        let profile = validate_companion_profile(sample_input()).expect("valid profile");
        assert_eq!(profile.name, "Miyori");
        assert_eq!(profile.avatar_path, None);
        assert_eq!(profile.voice_id, None);
    }

    #[test]
    fn companion_profile_validation_requires_a_name() {
        let mut input = sample_input();
        input.name = "  ".to_string();
        assert!(validate_companion_profile(input).is_err());
    }


    #[tokio::test]
    async fn companion_profile_crud_persists_in_local_sqlite() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory SQLite should connect");
        db::initialize(&pool)
            .await
            .expect("migrations should apply");

        let state = Arc::new(AppState::default());
        state.init_db(pool).expect("database should initialize");

        let created = create_companion_profile(state.clone(), sample_input())
            .await
            .expect("profile should be created");
        assert_eq!(created.name, "Miyori");

        let listed = list_companion_profiles(state.clone())
            .await
            .expect("profiles should list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, created.id);

        let mut edited = sample_input();
        edited.name = "Miyori Dev".to_string();
        let updated = update_companion_profile(state.clone(), created.id.clone(), edited)
            .await
            .expect("profile should update");
        assert_eq!(updated.name, "Miyori Dev");

        delete_companion_profile(state.clone(), created.id)
            .await
            .expect("profile should delete");
        assert!(
            list_companion_profiles(state)
                .await
                .expect("profiles should list")
                .is_empty()
        );
    }

    #[test]
    fn companion_profile_validation_enforces_personality_limit() {
        let mut input = sample_input();
        input.personality = "x".repeat(2001);
        assert!(validate_companion_profile(input).is_err());
    }
}

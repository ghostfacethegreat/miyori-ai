//! The browser application's HTTP server.
//!
//! The server owns the same SQLite database and service modules as the CLI. It
//! exposes a small JSON API, a server-sent event stream for live chat, and the
//! built React application. It binds to loopback by default; a non-loopback
//! bind refuses to start without `MIYORI_SERVER_TOKEN`.

use std::collections::HashMap;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{delete, get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio::sync::{
    Mutex, broadcast,
    mpsc::{self, UnboundedSender},
};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

use crate::{agents, chat, companions, config, db, memory, ollama, providers, secrets, skills};

// Avatar uploads: the handler rejects bodies over this size. The routes must
// also raise axum's 2 MB default body limit (see the route definitions), or
// the multipart parser rejects real avatars before the handler ever runs.
const AVATAR_LIMIT: usize = 25 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct WebEvent {
    pub event: String,
    pub payload: Value,
}

impl WebEvent {
    pub fn new(event: &str, payload: Value) -> Self {
        Self {
            event: event.to_string(),
            payload,
        }
    }
}

#[derive(Clone)]
pub struct WebState {
    pool: SqlitePool,
    events: broadcast::Sender<WebEvent>,
    cancels: Arc<Mutex<HashMap<String, UnboundedSender<()>>>>,
    token: Option<String>,
    started_at: i64,
}

impl WebState {
    pub fn new(pool: SqlitePool, token: Option<String>) -> Self {
        let (events, _) = broadcast::channel(512);
        Self {
            pool,
            events,
            cancels: Arc::new(Mutex::new(HashMap::new())),
            token,
            started_at: db::now_ms(),
        }
    }

    fn emit(&self, event: &str, payload: Value) {
        let _ = self.events.send(WebEvent::new(event, payload));
    }
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    fn unavailable(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_IMPLEMENTED,
            message: message.into(),
        }
    }
}

impl From<String> for ApiError {
    fn from(message: String) -> Self {
        ApiError::bad(message)
    }
}

impl From<&str> for ApiError {
    fn from(message: &str) -> Self {
        ApiError::bad(message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

pub fn app(state: WebState, dist: PathBuf) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/events", get(events))
        .route("/config", get(read_config))
        .route("/export", get(export_data))
        .route("/settings", get(list_settings))
        .route("/settings/{key}", get(get_setting).put(put_setting))
        .route("/runtime/local", get(local_runtime))
        .route("/runtime/local/start", post(start_local_runtime))
        .route("/agent/status", get(agent_status))
        .route(
            "/agent/settings",
            get(agent_settings).post(save_agent_settings),
        )
        .route("/agent/test", post(test_agent))
        .route("/sessions", get(list_sessions).post(create_session))
        .route("/sessions/{id}", delete(delete_session))
        .route(
            "/sessions/{id}/messages",
            get(list_messages).post(send_message),
        )
        .route("/sessions/{id}/chat", post(send_message))
        .route("/sessions/{id}/cancel", post(cancel_turn))
        .route("/companions", get(list_companions).post(create_companion))
        .route(
            "/companions/active",
            get(active_companion).put(set_active_companion),
        )
        .route(
            "/companions/{id}",
            put(update_companion).delete(delete_companion),
        )
        .route(
            "/companions/{id}/avatar",
            post(upload_avatar)
                .layer(DefaultBodyLimit::max(AVATAR_LIMIT + 1024 * 1024))
                .put(assign_avatar),
        )
        .route(
            "/avatars",
            post(upload_avatar_file).layer(DefaultBodyLimit::max(AVATAR_LIMIT + 1024 * 1024)),
        )
        .route("/providers/catalog", get(provider_catalog))
        .route(
            "/providers/connections",
            get(list_connections).post(save_connection),
        )
        .route("/providers/connections/{id}", delete(remove_connection))
        .route("/providers/openrouter/test", post(test_openrouter))
        .route("/providers/connections/{id}/test", post(test_connection))
        .route("/agents", get(list_agents).post(create_agent))
        .route(
            "/agents/{id}",
            get(get_agent).put(update_agent).delete(delete_agent),
        )
        .route("/skills", get(list_skills))
        .route("/skills/{id}/install", post(install_skill))
        .route("/skills/{id}/enabled", put(toggle_skill))
        .route("/skills/{id}", delete(remove_skill))
        .route("/memory", get(list_memory).post(create_memory))
        .route("/memory/{id}", put(update_memory).delete(delete_memory))
        .route(
            "/voice/settings",
            get(voice_settings).post(save_voice_settings),
        )
        .route("/voice/speak", post(synthesize_voice))
        .route("/vrm/settings", get(vrm_settings).post(save_vrm_settings))
        .with_state(state.clone());

    let api = if state.token.is_some() {
        api.layer(middleware::from_fn_with_state(state.clone(), require_token))
    } else {
        api
    };

    let avatars = ServeDir::new(config::data_dir().join("avatars"));
    let mut router = Router::new()
        .nest("/api", api)
        .nest_service("/avatars", avatars)
        .fallback_service(
            ServeDir::new(&dist).not_found_service(ServeFile::new(dist.join("index.html"))),
        );

    if std::env::var_os("MIYORI_DEV").is_some() {
        router = router.layer(CorsLayer::permissive());
    }
    if state.token.is_some() {
        router = router.layer(middleware::from_fn_with_state(state.clone(), guard_avatars));
    }
    router.layer(TraceLayer::new_for_http())
}

/// Length-independent token comparison so checks do not leak where two
/// tokens first differ.
fn token_matches(supplied: Option<&str>, expected: &str) -> bool {
    let Some(supplied) = supplied else {
        return false;
    };
    let (a, b) = (supplied.as_bytes(), expected.as_bytes());
    let mut diff = (a.len() ^ b.len()) as u8;
    for i in 0..a.len().max(b.len()) {
        diff |= a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0);
    }
    diff == 0
}

fn header_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .map(str::to_string)
        .or_else(|| {
            headers
                .get("x-miyori-token")
                .and_then(|value| value.to_str().ok())
                .map(str::to_string)
        })
}

fn query_token(uri: &axum::http::Uri) -> Option<String> {
    let query = uri.query()?;
    for pair in query.split('&') {
        if let Some(value) = pair.strip_prefix("token=") {
            return Some(percent_decode(value));
        }
    }
    None
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        decoded.push(byte);
                        index += 3;
                    }
                    Err(_) => {
                        decoded.push(b'%');
                        index += 1;
                    }
                }
            }
            b'+' => {
                decoded.push(b' ');
                index += 1;
            }
            byte => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "A valid Miyori server token is required." })),
    )
        .into_response()
}

async fn require_token(
    State(state): State<WebState>,
    headers: HeaderMap,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let Some(expected) = &state.token else {
        return next.run(request).await;
    };
    let supplied = header_token(&headers).or_else(|| {
        // EventSource cannot send headers, so the event stream (only)
        // also accepts the token as a query parameter. (Inside the nested
        // /api router the URI path has the prefix stripped.)
        if request.uri().path().ends_with("/events") {
            query_token(request.uri())
        } else {
            None
        }
    });
    if token_matches(supplied.as_deref(), expected) {
        next.run(request).await
    } else {
        unauthorized()
    }
}

/// Avatar files are served outside the `/api` router; when a token is set
/// they get the same protection (header, or `?token=` for loaders that
/// cannot send headers).
async fn guard_avatars(
    State(state): State<WebState>,
    headers: HeaderMap,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if !path.starts_with("/avatars") {
        return next.run(request).await;
    }
    let Some(expected) = &state.token else {
        return next.run(request).await;
    };
    let supplied = header_token(&headers).or_else(|| query_token(request.uri()));
    if token_matches(supplied.as_deref(), expected) {
        next.run(request).await
    } else {
        unauthorized()
    }
}

/// Starts the browser server and optionally opens the default browser.
pub async fn serve(open_browser: bool) -> Result<(), String> {
    let host = config::server_host();
    let port = config::server_port();
    let token = config::server_token();
    if !config::is_loopback_host(&host) && token.is_none() {
        return Err(format!(
            "Refusing to listen on {host} without MIYORI_SERVER_TOKEN. Set a token or bind to 127.0.0.1."
        ));
    }

    let data_dir = config::ensure_data_dir()?;
    let pool = db::connect(&data_dir).await?;
    skills::ensure_builtins(&pool).await?;
    let token_enabled = token.is_some();
    let state = WebState::new(pool, token);
    let dist = config::web_dist_dir();
    if !dist.join("index.html").is_file() {
        eprintln!(
            "Miyori: the browser build is missing at {}. Run `pnpm build` first (the server will still expose /api).",
            dist.display()
        );
    }

    let listener = tokio::net::TcpListener::bind((host.as_str(), port))
        .await
        .map_err(|error| format!("Could not listen on {host}:{port}: {error}"))?;
    let url = format!("http://{host}:{port}");
    println!("Miyori is running at {url}");
    println!("Data: {}", data_dir.display());
    if token_enabled {
        println!("Server token protection is enabled.");
    }

    if open_browser {
        open_url(&url);
    }

    axum::serve(listener, app(state, dist))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|error| format!("Miyori's server stopped: {error}"))
}

fn open_url(url: &str) {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";

    let _ = std::process::Command::new(program)
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

// ── Status and configuration ────────────────────────────────────────────────

async fn health(State(state): State<WebState>) -> Json<Value> {
    Json(json!({
        "name": "Miyori AI",
        "version": env!("CARGO_PKG_VERSION"),
        "status": "ok",
        "uptimeMs": db::now_ms() - state.started_at,
    }))
}

async fn read_config(State(state): State<WebState>) -> ApiResult<Json<Value>> {
    let profiles = companions::list(&state.pool).await?.len();
    let sessions = db::list_sessions(&state.pool).await?.len();
    let connections = providers::list_connections(&state.pool).await?.len();
    Ok(Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "dataDir": config::data_dir(),
        "database": config::database_path(),
        "serverUrl": config::server_url(),
        "ollamaUrl": ollama::base_url(),
        "companions": profiles,
        "sessions": sessions,
        "providerConnections": connections,
        "interfaces": ["browser", "cli"],
    })))
}

/// Downloads a portable snapshot. It never contains provider secrets.
async fn export_data(State(state): State<WebState>) -> ApiResult<Json<Value>> {
    Ok(Json(crate::export::snapshot(&state.pool).await?))
}

async fn list_settings(State(state): State<WebState>) -> ApiResult<Json<Value>> {
    let settings = db::list_settings(&state.pool).await?;
    // Never hand back values stored under secret-like keys (legacy rows or
    // direct database edits); credentials live in the secrets file.
    let redacted: Vec<Value> = settings
        .iter()
        .map(|row| {
            json!({
                "key": row.key,
                "value": if config::is_secret_like_setting_key(&row.key) {
                    Value::Null
                } else {
                    Value::String(row.value.clone())
                },
                "updated_at": row.updated_at,
            })
        })
        .collect();
    Ok(Json(json!({ "settings": redacted })))
}

async fn get_setting(
    State(state): State<WebState>,
    Path(key): Path<String>,
) -> ApiResult<Json<Value>> {
    if config::is_secret_like_setting_key(&key) {
        return Ok(Json(json!({ "key": key, "value": Value::Null })));
    }
    let value = db::get_setting(&state.pool, &key).await?;
    Ok(Json(json!({ "key": key, "value": value })))
}

#[derive(Deserialize)]
struct SettingInput {
    value: String,
}

fn reject_secret_setting_key(key: &str) -> Result<(), ApiError> {
    if config::is_secret_like_setting_key(key) {
        return Err(ApiError::bad(
            "Secrets cannot be stored in settings. Use the provider or voice credential endpoints.",
        ));
    }
    Ok(())
}

async fn put_setting(
    State(state): State<WebState>,
    Path(key): Path<String>,
    Json(input): Json<SettingInput>,
) -> ApiResult<Json<Value>> {
    reject_secret_setting_key(&key)?;
    db::set_setting(&state.pool, &key, &input.value).await?;
    Ok(Json(json!({ "key": key, "value": input.value })))
}

// ── Runtime ─────────────────────────────────────────────────────────────────

async fn local_runtime() -> Json<ollama::LocalRuntime> {
    Json(ollama::probe(&ollama::base_url()).await)
}

async fn start_local_runtime() -> ApiResult<Json<ollama::LocalRuntime>> {
    let runtime = ollama::start_and_wait(&ollama::base_url()).await?;
    Ok(Json(runtime))
}

async fn agent_status() -> Json<Value> {
    Json(json!({
        "available": false,
        "executablePath": null,
        "version": null,
        "message": "The remote Goose/ACP agent runtime is not available in the browser build yet. Use on-device chat or a configured model provider.",
        "mode": "local",
        "endpoint": null,
        "workspace": chat::LOCAL_WORKSPACE,
    }))
}

async fn agent_settings() -> Json<Value> {
    Json(json!({
        "mode": "local",
        "endpoint": "",
        "workspace": chat::LOCAL_WORKSPACE,
        "hasSecret": false,
    }))
}

async fn save_agent_settings(Json(_input): Json<Value>) -> ApiResult<Json<Value>> {
    Err(ApiError::unavailable(
        "Remote agent settings are not available in the browser build yet. The desktop shell still owns that migration.",
    ))
}

async fn test_agent() -> ApiResult<Json<Value>> {
    Err(ApiError::unavailable(
        "No remote agent runtime is configured in this build.",
    ))
}

// ── Sessions and chat ───────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionView {
    session_id: String,
    label: String,
    workspace: String,
    goose_session_id: Option<String>,
    state: &'static str,
    error: Option<String>,
    created_at: i64,
    updated_at: i64,
}

fn session_view(row: db::SessionRow) -> SessionView {
    SessionView {
        state: if row.last_error.is_some() {
            "error"
        } else {
            "idle"
        },
        error: row.last_error.clone(),
        session_id: row.id,
        label: row.title,
        workspace: row.workspace,
        goose_session_id: row.goose_session_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

async fn list_sessions(State(state): State<WebState>) -> ApiResult<Json<Vec<SessionView>>> {
    let rows = db::list_sessions(&state.pool).await?;
    Ok(Json(rows.into_iter().map(session_view).collect()))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SessionInput {
    workspace: Option<String>,
    title: Option<String>,
}

fn clip_title(text: &str) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        "New conversation".to_string()
    } else if clean.chars().count() <= 64 {
        clean
    } else {
        let mut clipped: String = clean.chars().take(64).collect();
        if let Some(index) = clipped.rfind(' ') {
            clipped.truncate(index);
        }
        format!("{}…", clipped.trim_end())
    }
}

async fn create_session(
    State(state): State<WebState>,
    Json(input): Json<SessionInput>,
) -> ApiResult<Json<SessionView>> {
    let workspace = input
        .workspace
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(chat::LOCAL_WORKSPACE)
        .to_string();

    if let Some(id) = workspace.strip_prefix(chat::PROVIDER_PREFIX) {
        if providers::get_connection(&state.pool, id).await?.is_none() {
            return Err(ApiError::bad("That provider connection does not exist."));
        }
    } else if workspace != chat::LOCAL_WORKSPACE && !workspace.starts_with('/') {
        return Err(ApiError::bad(
            "Workspace must be local://companion, provider://<id>, or an absolute path.",
        ));
    }

    let id = db::new_id("session");
    let now = db::now_ms();
    db::insert_session(
        &state.pool,
        &db::SessionRow {
            id: id.clone(),
            workspace,
            goose_session_id: None,
            title: clip_title(input.title.as_deref().unwrap_or_default()),
            created_at: now,
            updated_at: now,
            last_error: None,
        },
    )
    .await?;
    let row = db::get_session(&state.pool, &id)
        .await?
        .ok_or_else(|| ApiError::not_found("The session disappeared after saving."))?;
    let view = session_view(row);
    state.emit("miyori:session-updated", json!({ "session": &view }));
    Ok(Json(view))
}

async fn delete_session(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    if db::get_session(&state.pool, &id).await?.is_none() {
        return Err(ApiError::not_found("No conversation matches that id."));
    }
    db::delete_session(&state.pool, &id).await?;
    Ok(Json(json!({ "deleted": true, "sessionId": id })))
}

async fn list_messages(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Vec<db::UiMessage>>> {
    if db::get_session(&state.pool, &id).await?.is_none() {
        return Err(ApiError::not_found("No conversation matches that id."));
    }
    Ok(Json(db::list_messages(&state.pool, &id).await?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChatInput {
    prompt: String,
    #[serde(default)]
    agent_id: Option<String>,
    #[serde(default)]
    model: Option<String>,
    /// Vision attachments as data URLs (see chat::validate_image_data_urls).
    #[serde(default)]
    images: Vec<String>,
}

async fn send_message(
    State(state): State<WebState>,
    Path(id): Path<String>,
    Json(input): Json<ChatInput>,
) -> ApiResult<Json<Value>> {
    let session = db::get_session(&state.pool, &id)
        .await?
        .ok_or_else(|| ApiError::not_found("No conversation matches that id."))?;
    if session.last_error.is_some() {
        db::set_session_error(&state.pool, &id, None).await?;
    }
    chat::validate_image_data_urls(&input.images).map_err(ApiError::bad)?;

    let (cancel_tx, mut cancel_rx) = mpsc::unbounded_channel();
    state.cancels.lock().await.insert(id.clone(), cancel_tx);

    let events = state.events.clone();
    let stream_session = id.clone();
    let result = {
        let on_token = |token: &str| {
            let _ = events.send(WebEvent::new(
                "miyori:stream",
                json!({ "sessionId": stream_session, "text": token }),
            ));
        };
        chat::run_turn(
            &state.pool,
            &id,
            &input.prompt,
            chat::TurnOptions {
                agent_id: input.agent_id.as_deref(),
                model: input.model.as_deref(),
                images: &input.images,
            },
            &mut cancel_rx,
            on_token,
        )
        .await
    };
    state.cancels.lock().await.remove(&id);

    match result {
        Ok(outcome) => {
            if outcome.cancelled {
                state.emit("miyori:cancelled", json!({ "sessionId": id }));
            } else {
                state.emit("miyori:finished", json!({ "sessionId": id }));
            }
            if let Some(row) = db::get_session(&state.pool, &id).await? {
                state.emit(
                    "miyori:session-updated",
                    json!({ "session": session_view(row) }),
                );
            }
            Ok(Json(json!({
                "sessionId": id,
                "text": outcome.text,
                "cancelled": outcome.cancelled,
            })))
        }
        Err(error) => {
            state.emit("miyori:error", json!({ "sessionId": id, "message": error }));
            Err(ApiError::bad(error))
        }
    }
}

async fn cancel_turn(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let sender = state.cancels.lock().await.get(&id).cloned();
    match sender {
        Some(sender) => {
            let _ = sender.send(());
            Ok(Json(json!({ "cancelled": true, "sessionId": id })))
        }
        None => Ok(Json(json!({ "cancelled": false, "sessionId": id }))),
    }
}

// ── Companions ──────────────────────────────────────────────────────────────

async fn list_companions(
    State(state): State<WebState>,
) -> ApiResult<Json<Vec<companions::Companion>>> {
    Ok(Json(companions::list(&state.pool).await?))
}

async fn active_companion(
    State(state): State<WebState>,
) -> ApiResult<Json<Option<companions::Companion>>> {
    Ok(Json(companions::active(&state.pool).await?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActiveCompanionInput {
    profile_id: Option<String>,
}

async fn set_active_companion(
    State(state): State<WebState>,
    Json(input): Json<ActiveCompanionInput>,
) -> ApiResult<Json<Option<companions::Companion>>> {
    Ok(Json(
        companions::set_active(&state.pool, input.profile_id.as_deref()).await?,
    ))
}

async fn create_companion(
    State(state): State<WebState>,
    Json(input): Json<companions::CompanionInput>,
) -> ApiResult<Json<companions::Companion>> {
    Ok(Json(companions::create(&state.pool, &input).await?))
}

async fn update_companion(
    State(state): State<WebState>,
    Path(id): Path<String>,
    Json(input): Json<companions::CompanionInput>,
) -> ApiResult<Json<companions::Companion>> {
    Ok(Json(companions::update(&state.pool, &id, &input).await?))
}

async fn delete_companion(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let removed = companions::delete(&state.pool, &id).await?;
    Ok(Json(json!({ "deleted": removed })))
}

fn valid_vrm_bytes(bytes: &[u8]) -> Result<&'static str, ApiError> {
    if bytes.len() < 12 || &bytes[0..4] != b"glTF" {
        return Err(ApiError::bad(
            "That file is not a binary glTF/VRM avatar (missing the glTF header).",
        ));
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 {
        return Err(ApiError::bad(
            "Only glTF/VRM version 2 avatars are supported.",
        ));
    }
    Ok("vrm")
}

async fn save_vrm_upload(mut multipart: Multipart, name_prefix: &str) -> ApiResult<String> {
    if let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|error| ApiError::bad(format!("Could not read the upload: {error}")))?
    {
        let file_name = field.file_name().unwrap_or("avatar.vrm").to_string();
        let extension = std::path::Path::new(&file_name)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("vrm")
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "vrm" | "glb") {
            return Err(ApiError::bad("Avatars must be .vrm or .glb files."));
        }

        let mut bytes = Vec::new();
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|error| ApiError::bad(format!("Could not read the upload: {error}")))?
        {
            if bytes.len() + chunk.len() > AVATAR_LIMIT {
                return Err(ApiError::bad("Avatars must be 25 MB or smaller."));
            }
            bytes.extend_from_slice(&chunk);
        }
        valid_vrm_bytes(&bytes)?;

        let dir = config::ensure_data_dir()?.join("avatars");
        tokio::fs::create_dir_all(&dir).await.map_err(|error| {
            ApiError::bad(format!("Could not create the avatar folder: {error}"))
        })?;
        let safe_id: String = name_prefix
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                    character
                } else {
                    '_'
                }
            })
            .collect();
        let path = dir.join(format!("{safe_id}.{extension}"));
        tokio::fs::write(&path, &bytes)
            .await
            .map_err(|error| ApiError::bad(format!("Could not save the avatar: {error}")))?;
        return Ok(path.to_string_lossy().into_owned());
    }
    Err(ApiError::bad("Choose a .vrm or .glb file to upload."))
}

async fn upload_avatar(
    State(state): State<WebState>,
    Path(id): Path<String>,
    multipart: Multipart,
) -> ApiResult<Json<companions::Companion>> {
    if companions::get(&state.pool, &id).await?.is_none() {
        return Err(ApiError::not_found("No companion matches that id."));
    }
    let path = save_vrm_upload(multipart, &id).await?;
    Ok(Json(
        companions::assign_avatar(&state.pool, &id, Some(&path)).await?,
    ))
}

async fn upload_avatar_file(multipart: Multipart) -> ApiResult<Json<Value>> {
    let prefix = db::new_id("avatar");
    let path = save_vrm_upload(multipart, &prefix).await?;
    let file_name = std::path::Path::new(&path)
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Json(json!({
        "path": path,
        "url": format!("/avatars/{file_name}"),
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AvatarInput {
    avatar_path: Option<String>,
}

async fn assign_avatar(
    State(state): State<WebState>,
    Path(id): Path<String>,
    Json(input): Json<AvatarInput>,
) -> ApiResult<Json<companions::Companion>> {
    Ok(Json(
        companions::assign_avatar(&state.pool, &id, input.avatar_path.as_deref()).await?,
    ))
}

// ── Providers ──────────────────────────────────────────────────────────────

fn connection_view(connection: providers::ProviderConnection, has_key: bool) -> Value {
    json!({
        "id": connection.id,
        "kind": connection.kind,
        "label": connection.label,
        "baseUrl": connection.base_url,
        "modelId": connection.model_id,
        "hasKey": has_key,
        "createdAt": connection.created_at,
        "updatedAt": connection.updated_at,
    })
}

async fn provider_catalog() -> ApiResult<Json<providers::CatalogSummary>> {
    let models = providers::fetch_openrouter_catalog().await?;
    Ok(Json(providers::summarize(models)))
}

async fn list_connections(State(state): State<WebState>) -> ApiResult<Json<Vec<Value>>> {
    let mut out = Vec::new();
    for connection in providers::list_connections(&state.pool).await? {
        let account = providers::secret_account(connection.kind, &connection.id);
        let has_key = secrets::has(&account);
        out.push(connection_view(connection, has_key));
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionInput {
    #[serde(default)]
    id: Option<String>,
    kind: String,
    label: String,
    base_url: String,
    #[serde(default)]
    model_id: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
}

async fn save_connection(
    State(state): State<WebState>,
    Json(input): Json<ConnectionInput>,
) -> ApiResult<Json<Value>> {
    let kind = providers::ProviderKind::parse(&input.kind)?;
    let id = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| db::new_id("provider"));

    let mut connection = providers::upsert_connection(
        &state.pool,
        &id,
        kind,
        &input.label,
        &input.base_url,
        input.model_id.as_deref(),
    )
    .await?;

    let account = providers::secret_account(kind, &connection.id);
    if let Some(key) = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        secrets::set(&account, key)?;
    }
    let has_key = secrets::has(&account);
    connection.has_key = has_key;
    Ok(Json(connection_view(connection, has_key)))
}

async fn remove_connection(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let connection = providers::get_connection(&state.pool, &id).await?;
    let removed = providers::delete_connection(&state.pool, &id).await?;
    if let Some(connection) = connection {
        // OpenRouter connections share one API key; only delete it when the
        // last OpenRouter connection goes away.
        let shared_key_still_used = matches!(connection.kind, providers::ProviderKind::Openrouter)
            && providers::list_connections(&state.pool)
                .await?
                .iter()
                .any(|remaining| matches!(remaining.kind, providers::ProviderKind::Openrouter));
        if !shared_key_still_used {
            let account = providers::secret_account(connection.kind, &connection.id);
            let _ = secrets::delete(&account);
        }
    }
    Ok(Json(json!({ "deleted": removed })))
}

async fn test_openrouter() -> ApiResult<Json<providers::OpenRouterKeyStatus>> {
    let key = secrets::get(providers::OPENROUTER_KEY_ACCOUNT)?
        .ok_or_else(|| ApiError::bad("Add an OpenRouter API key first."))?;
    Ok(Json(providers::verify_openrouter_key(&key).await?))
}

async fn test_connection(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let connection = providers::get_connection(&state.pool, &id)
        .await?
        .ok_or_else(|| ApiError::not_found("That provider connection no longer exists."))?;
    if matches!(connection.kind, providers::ProviderKind::Openrouter) {
        let status = test_openrouter().await?;
        return Ok(Json(
            json!({ "ok": true, "kind": "openrouter", "status": status.0 }),
        ));
    }

    let account = providers::secret_account(connection.kind, &connection.id);
    let key = secrets::get(&account)?
        .ok_or_else(|| ApiError::bad("Add an API key for this connection first."))?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| ApiError::bad(format!("Could not prepare the check: {error}")))?;
    let response = client
        .get(format!(
            "{}/models",
            connection.base_url.trim_end_matches('/')
        ))
        .bearer_auth(key)
        .send()
        .await
        .map_err(|error| ApiError::bad(format!("Could not reach the provider: {error}")))?;
    let status = response.status();
    if !status.is_success() {
        return Err(ApiError::bad(format!(
            "The provider answered with HTTP {status}."
        )));
    }
    let body: Value = response.json().await.map_err(|error| {
        ApiError::bad(format!("The provider returned unreadable JSON: {error}"))
    })?;
    let count = body["data"].as_array().map(Vec::len).unwrap_or(0);
    Ok(Json(
        json!({ "ok": true, "kind": connection.kind, "models": count }),
    ))
}

// ── Agents ─────────────────────────────────────────────────────────────────

async fn list_agents(State(state): State<WebState>) -> ApiResult<Json<Vec<agents::Agent>>> {
    Ok(Json(agents::list(&state.pool).await?))
}

async fn get_agent(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<agents::Agent>> {
    agents::get(&state.pool, &id)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::not_found("No agent matches that id."))
}

async fn create_agent(
    State(state): State<WebState>,
    Json(input): Json<agents::AgentInput>,
) -> ApiResult<Json<agents::Agent>> {
    Ok(Json(agents::create(&state.pool, &input).await?))
}

async fn update_agent(
    State(state): State<WebState>,
    Path(id): Path<String>,
    Json(input): Json<agents::AgentInput>,
) -> ApiResult<Json<agents::Agent>> {
    Ok(Json(agents::update(&state.pool, &id, &input).await?))
}

async fn delete_agent(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    Ok(Json(
        json!({ "deleted": agents::delete(&state.pool, &id).await? }),
    ))
}

// ── Skills ─────────────────────────────────────────────────────────────────

async fn list_skills(State(state): State<WebState>) -> ApiResult<Json<Vec<skills::Skill>>> {
    skills::ensure_builtins(&state.pool).await?;
    Ok(Json(skills::list(&state.pool).await?))
}

async fn install_skill(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<skills::Skill>> {
    Ok(Json(skills::install(&state.pool, &id).await?))
}

#[derive(Deserialize)]
struct EnabledInput {
    enabled: bool,
}

async fn toggle_skill(
    State(state): State<WebState>,
    Path(id): Path<String>,
    Json(input): Json<EnabledInput>,
) -> ApiResult<Json<skills::Skill>> {
    Ok(Json(
        skills::set_enabled(&state.pool, &id, input.enabled).await?,
    ))
}

async fn remove_skill(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    Ok(Json(
        json!({ "deleted": skills::remove(&state.pool, &id).await? }),
    ))
}

// ── Memory ─────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct ScopeQuery {
    scope: Option<String>,
}

async fn list_memory(
    State(state): State<WebState>,
    Query(query): Query<ScopeQuery>,
) -> ApiResult<Json<Vec<memory::Memory>>> {
    Ok(Json(
        memory::list(&state.pool, query.scope.as_deref()).await?,
    ))
}

async fn create_memory(
    State(state): State<WebState>,
    Json(input): Json<memory::MemoryInput>,
) -> ApiResult<Json<memory::Memory>> {
    Ok(Json(memory::create(&state.pool, &input).await?))
}

async fn update_memory(
    State(state): State<WebState>,
    Path(id): Path<String>,
    Json(input): Json<memory::MemoryInput>,
) -> ApiResult<Json<memory::Memory>> {
    Ok(Json(memory::update(&state.pool, &id, &input).await?))
}

async fn delete_memory(
    State(state): State<WebState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    Ok(Json(
        json!({ "deleted": memory::delete(&state.pool, &id).await? }),
    ))
}

// ── Voice and VRM settings ─────────────────────────────────────────────────

async fn voice_settings(State(state): State<WebState>) -> ApiResult<Json<Value>> {
    // The browser UI expects plain strings (it trims them) and `hasApiKey`;
    // `hasKey` is kept as an alias for API clients.
    let has_key = secrets::has("miyori.elevenlabs.api-key");
    Ok(Json(json!({
        "provider": db::get_setting(&state.pool, "voice.provider").await?.unwrap_or_else(|| "system".to_string()),
        "voiceId": db::get_setting(&state.pool, "voice.voice-id").await?.unwrap_or_default(),
        "modelId": db::get_setting(&state.pool, "voice.model-id").await?.unwrap_or_default(),
        "hasKey": has_key,
        "hasApiKey": has_key,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoiceInput {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    voice_id: Option<String>,
    #[serde(default)]
    model_id: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
}

async fn save_voice_settings(
    State(state): State<WebState>,
    Json(input): Json<VoiceInput>,
) -> ApiResult<Json<Value>> {
    if let Some(provider) = input.provider.as_deref() {
        db::set_setting(&state.pool, "voice.provider", provider.trim()).await?;
    }
    if let Some(voice) = input.voice_id.as_deref() {
        db::set_setting(&state.pool, "voice.voice-id", voice.trim()).await?;
    }
    if let Some(model) = input.model_id.as_deref() {
        db::set_setting(&state.pool, "voice.model-id", model.trim()).await?;
    }
    if let Some(key) = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        secrets::set("miyori.elevenlabs.api-key", key)?;
    }
    voice_settings(State(state)).await
}

#[derive(Deserialize)]
struct SpeakInput {
    text: String,
}

/// Proxies a user-triggered neural speech request with the user's own key.
/// The key never reaches the browser, and no request is made without a key.
async fn synthesize_voice(
    State(state): State<WebState>,
    Json(input): Json<SpeakInput>,
) -> ApiResult<Response> {
    let text = input.text.trim();
    if text.is_empty() {
        return Err(ApiError::bad("Nothing to speak."));
    }
    if text.chars().count() > 2000 {
        return Err(ApiError::bad(
            "Speech text must be 2000 characters or fewer.",
        ));
    }
    let key = secrets::get("miyori.elevenlabs.api-key")?.ok_or_else(|| {
        ApiError::unavailable(
            "Neural voice is optional and no ElevenLabs key is configured. The browser's built-in voice still works for free.",
        )
    })?;
    let voice_id = db::get_setting(&state.pool, "voice.voice-id")
        .await?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| ApiError::bad("Save an ElevenLabs voice ID first."))?;
    let model_id = db::get_setting(&state.pool, "voice.model-id")
        .await?
        .unwrap_or_else(|| "eleven_v4_turbo".to_string());

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| ApiError::bad(format!("Could not prepare the speech request: {error}")))?;
    let response = client
        .post(format!(
            "https://api.elevenlabs.io/v1/text-to-speech/{}",
            voice_id.trim()
        ))
        .header("xi-api-key", key)
        .header("accept", "audio/mpeg")
        .json(&json!({ "text": text, "model_id": model_id }))
        .send()
        .await
        .map_err(|error| ApiError::bad(format!("Could not reach the voice provider: {error}")))?;

    if !response.status().is_success() {
        let status = response.status();
        return Err(ApiError::bad(format!(
            "The voice provider rejected the request (HTTP {status}). Check your key, voice ID and credits."
        )));
    }
    let audio = response
        .bytes()
        .await
        .map_err(|error| ApiError::bad(format!("Could not read the voice audio: {error}")))?;
    Ok(([(axum::http::header::CONTENT_TYPE, "audio/mpeg")], audio).into_response())
}

async fn vrm_settings() -> Json<Value> {
    // Matches the shape the browser UI was built against (the desktop shell
    // enriches this with live token balances). Token counts are unknown to
    // the server, so they stay null/0 rather than being faked.
    let has_key = secrets::has("miyori.riggle.api-key");
    Json(json!({
        "provider": "riggle",
        "hasKey": has_key,
        "hasApiKey": has_key,
        "apiTokens": Value::Null,
        "imageCostTokens": 25,
        "lastJobId": Value::Null,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VrmInput {
    #[serde(default)]
    api_key: Option<String>,
}

async fn save_vrm_settings(Json(input): Json<VrmInput>) -> ApiResult<Json<Value>> {
    if let Some(key) = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        secrets::set("miyori.riggle.api-key", key)?;
    }
    Ok(vrm_settings().await)
}

// ── Events ─────────────────────────────────────────────────────────────────

async fn events(
    State(state): State<WebState>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let receiver = state.events.subscribe();
    let stream = futures_util::stream::unfold(receiver, |mut receiver| async move {
        loop {
            match receiver.recv().await {
                Ok(event) => {
                    let data = Event::default()
                        .event(event.event)
                        .data(event.payload.to_string());
                    return Some((Ok::<Event, Infallible>(data), receiver));
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use sqlx::sqlite::SqlitePoolOptions;
    use tower::ServiceExt;

    async fn test_app() -> (Router, SqlitePool) {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("memory db");
        db::initialize(&pool).await.expect("migrations");
        skills::ensure_builtins(&pool).await.expect("skills");
        let state = WebState::new(pool.clone(), None);
        (app(state, PathBuf::from("dist")), pool)
    }

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(match body {
                Some(body) => Body::from(body.to_string()),
                None => Body::empty(),
            })
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, value)
    }

    #[tokio::test]
    async fn health_and_config_are_public_and_secret_free() {
        let (app, _pool) = test_app().await;
        let (status, body) = call(&app, "GET", "/api/health", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["name"], "Miyori AI");

        let (status, body) = call(&app, "GET", "/api/config", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.get("interfaces").is_some());
        assert!(!body.to_string().contains("apiKey"));
    }

    #[tokio::test]
    async fn sessions_are_created_listed_and_deleted() {
        let (app, _pool) = test_app().await;
        let (status, session) = call(
            &app,
            "POST",
            "/api/sessions",
            Some(json!({ "title": "Hello there" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let id = session["sessionId"].as_str().expect("id").to_string();
        assert_eq!(session["workspace"], chat::LOCAL_WORKSPACE);

        let (_, sessions) = call(&app, "GET", "/api/sessions", None).await;
        assert_eq!(sessions.as_array().expect("array").len(), 1);

        let (status, _) = call(&app, "DELETE", &format!("/api/sessions/{id}"), None).await;
        assert_eq!(status, StatusCode::OK);
        let (_, sessions) = call(&app, "GET", "/api/sessions", None).await;
        assert!(sessions.as_array().expect("array").is_empty());
    }

    #[tokio::test]
    async fn companions_agents_skills_and_memory_are_real_crud() {
        let (app, _pool) = test_app().await;

        let (status, companion) = call(
            &app,
            "POST",
            "/api/companions",
            Some(json!({ "name": "Hana", "personality": "Warm" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(companion["name"], "Hana");
        let (_, active) = call(&app, "GET", "/api/companions/active", None).await;
        assert_eq!(active["name"], "Hana");

        let (status, agent) = call(
            &app,
            "POST",
            "/api/agents",
            Some(json!({ "name": "Reviewer", "systemPrompt": "Be exact." })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(agent["id"].as_str().is_some());

        let (_, listed) = call(&app, "GET", "/api/skills", None).await;
        assert!(!listed.as_array().expect("skills").is_empty());

        let (status, memory) = call(
            &app,
            "POST",
            "/api/memory",
            Some(json!({ "scope": "global", "content": "Likes minimal design" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let memory_id = memory["id"].as_str().expect("memory id");
        let (status, _) = call(&app, "DELETE", &format!("/api/memory/{memory_id}"), None).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn secret_like_settings_are_rejected() {
        let (app, _pool) = test_app().await;
        let (status, body) = call(
            &app,
            "PUT",
            "/api/settings/openrouter.api-key",
            Some(json!({ "value": "sk-nope" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("Secrets"));
    }

    #[tokio::test]
    async fn cancel_without_a_running_turn_is_reported_honestly() {
        let (app, _pool) = test_app().await;
        let (_, session) = call(&app, "POST", "/api/sessions", Some(json!({}))).await;
        let id = session["sessionId"].as_str().expect("id");
        let (status, body) = call(&app, "POST", &format!("/api/sessions/{id}/cancel"), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["cancelled"], false);
    }

    #[tokio::test]
    async fn token_protection_rejects_unauthenticated_api_calls() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("db");
        db::initialize(&pool).await.expect("migrations");
        let state = WebState::new(pool, Some("test-token".to_string()));
        let app = app(state, PathBuf::from("dist"));

        let request = Request::builder()
            .uri("/api/sessions")
            .body(Body::empty())
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let request = Request::builder()
            .uri("/api/sessions")
            .header("authorization", "Bearer test-token")
            .body(Body::empty())
            .expect("request");
        let response = app.oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn query_token_unlocks_only_headerless_transports_and_avatars() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("db");
        db::initialize(&pool).await.expect("migrations");
        let state = WebState::new(pool, Some("test-token".to_string()));
        let app = app(state, PathBuf::from("dist"));

        // EventSource cannot send headers, so /api/events accepts ?token=.
        let request = Request::builder()
            .uri("/api/events?token=test-token")
            .body(Body::empty())
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::OK);

        let request = Request::builder()
            .uri("/api/events?token=wrong")
            .body(Body::empty())
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        // The query token must not unlock ordinary JSON API routes.
        let request = Request::builder()
            .uri("/api/sessions?token=test-token")
            .body(Body::empty())
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        // Avatars sit outside /api but get the same guard when a token set.
        let request = Request::builder()
            .uri("/avatars/missing.vrm")
            .body(Body::empty())
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let request = Request::builder()
            .uri("/avatars/missing.vrm?token=test-token")
            .body(Body::empty())
            .expect("request");
        let response = app.oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn deleting_one_openrouter_connection_keeps_the_shared_key() {
        // Isolate the secrets file in a temp data dir so the real one is
        // never touched by this test.
        let dir = tempfile::tempdir().expect("temp data dir");
        // SAFETY: the suite tolerates a temporary MIYORI_DATA_DIR (paths are
        // never asserted exactly); restored at the end of the test.
        unsafe { std::env::set_var("MIYORI_DATA_DIR", dir.path()) };
        let (app, _pool) = test_app().await;

        let save = |label: &'static str| {
            let app = app.clone();
            async move {
                call(
                    &app,
                    "POST",
                    "/api/providers/connections",
                    Some(json!({
                        "kind": "openrouter",
                        "label": label,
                        "baseUrl": "https://openrouter.ai/api/v1",
                        "modelId": "openai/gpt-4o-mini",
                        "apiKey": "shared-test-key",
                    })),
                )
                .await
            }
        };
        let (status, first) = save("First").await;
        assert_eq!(status, StatusCode::OK, "{first}");
        let (status, second) = save("Second").await;
        assert_eq!(status, StatusCode::OK, "{second}");
        let first_id = first["id"].as_str().expect("first id").to_string();
        let second_id = second["id"].as_str().expect("second id").to_string();
        assert!(secrets::has(providers::OPENROUTER_KEY_ACCOUNT));

        let (status, _) = call(
            &app,
            "DELETE",
            &format!("/api/providers/connections/{first_id}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            secrets::has(providers::OPENROUTER_KEY_ACCOUNT),
            "shared key must survive while another OpenRouter connection exists"
        );

        let (status, _) = call(
            &app,
            "DELETE",
            &format!("/api/providers/connections/{second_id}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            !secrets::has(providers::OPENROUTER_KEY_ACCOUNT),
            "key should be removed with the last OpenRouter connection"
        );
        // SAFETY: see the set_var above.
        unsafe { std::env::remove_var("MIYORI_DATA_DIR") };
    }

    #[test]
    fn token_matching_is_exact_and_length_safe() {
        assert!(token_matches(Some("secret"), "secret"));
        assert!(!token_matches(Some("secret"), "secre"));
        assert!(!token_matches(Some("secre"), "secret"));
        assert!(!token_matches(Some("secret!"), "secret"));
        assert!(!token_matches(None, "secret"));
        assert!(!token_matches(Some(""), "secret"));
    }

    #[tokio::test]
    async fn voice_and_vrm_settings_match_the_frontend_contract() {
        // The settings modal trims voiceId/modelId and the VRM studio reads
        // apiTokens/hasApiKey directly; nulls or missing keys white-screen
        // both panels. Pin the contract here.
        let (app, _pool) = test_app().await;

        let (status, body) = call(&app, "GET", "/api/voice/settings", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body["voiceId"].is_string(), "voiceId: {body}");
        assert!(body["modelId"].is_string(), "modelId: {body}");
        assert!(body["hasKey"].is_boolean(), "hasKey: {body}");
        assert!(body["hasApiKey"].is_boolean(), "hasApiKey: {body}");

        let (status, body) = call(&app, "GET", "/api/vrm/settings", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["provider"], "riggle");
        assert!(body["hasKey"].is_boolean(), "hasKey: {body}");
        assert!(body["hasApiKey"].is_boolean(), "hasApiKey: {body}");
        assert!(body["apiTokens"].is_null(), "apiTokens: {body}");
        assert!(body["imageCostTokens"].is_number(), "cost: {body}");
        assert!(body["lastJobId"].is_null(), "lastJobId: {body}");
    }

    #[tokio::test]
    async fn avatar_upload_accepts_files_larger_than_the_default_body_limit() {
        // Axum's default request body limit is 2 MB, but real VRM avatars are
        // usually larger; the upload routes raise it to AVATAR_LIMIT. This
        // regression test uploads a 3 MB payload both with an invalid glTF
        // header (rejected by handler validation, nothing written) and with a
        // valid header (accepted; the written file is removed afterwards).
        let (app, _pool) = test_app().await;
        let boundary = "miyori-test-boundary";
        let upload = |payload: Vec<u8>| {
            let mut body = Vec::new();
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
                     filename=\"test.vrm\"\r\nContent-Type: model/gltf-binary\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(&payload);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            body
        };
        let post_avatar = |app: &Router, payload: Vec<u8>| {
            let app = app.clone();
            async move {
                let request = Request::builder()
                    .method("POST")
                    .uri("/api/avatars")
                    .header(
                        "content-type",
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(upload(payload)))
                    .expect("request");
                let response = app.oneshot(request).await.expect("response");
                let status = response.status();
                let bytes = response
                    .into_body()
                    .collect()
                    .await
                    .expect("body")
                    .to_bytes();
                let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
                (status, value)
            }
        };

        let oversized = 3 * 1024 * 1024;
        let (status, body) = post_avatar(&app, vec![0u8; oversized]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let error = body["error"].as_str().unwrap_or("");
        assert!(
            error.contains("glTF header"),
            "expected handler validation, got: {error}"
        );

        let mut valid = vec![0u8; oversized];
        valid[0..4].copy_from_slice(b"glTF");
        valid[4..8].copy_from_slice(&2u32.to_le_bytes());
        let (status, body) = post_avatar(&app, valid).await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        let saved = body["path"].as_str().expect("saved avatar path");
        assert!(saved.ends_with(".vrm"), "unexpected path: {saved}");
        let _ = tokio::fs::remove_file(saved).await;
    }
}

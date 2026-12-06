//! Legacy Tauri desktop shell.
//!
//! Miyori's product interfaces are the browser application and the `miyori`
//! CLI. This module is retained behind the `desktop` cargo feature only while
//! the remote ACP/Goose functionality it contains is migrated to the shared
//! services. It is not built by default.

#[path = "acp.rs"]
mod acp;

use std::sync::Arc;

use tauri::{Emitter, Manager, RunEvent};

use crate::{db, ollama, providers};

pub use acp::AppState;

#[tauri::command]
async fn detect_goose(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<acp::GooseStatus, String> {
    Ok(acp::detect_agent_status(app, Arc::clone(&state)).await)
}

#[tauri::command]
async fn get_agent_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<acp::AgentSettings, String> {
    acp::get_agent_settings(app, Arc::clone(&state)).await
}

#[tauri::command]
async fn save_remote_agent_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    endpoint: String,
    workspace: String,
    secret: String,
) -> Result<acp::AgentSettings, String> {
    acp::save_remote_agent_settings(app, Arc::clone(&state), endpoint, workspace, secret).await
}

#[tauri::command]
async fn test_agent_connection(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<String, String> {
    acp::test_agent_connection(app, Arc::clone(&state)).await
}

#[tauri::command]
async fn use_local_agent_runtime(state: tauri::State<'_, Arc<AppState>>) -> Result<(), String> {
    acp::use_local_agent_runtime(Arc::clone(&state)).await
}

#[tauri::command]
async fn get_voice_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<acp::VoiceSettings, String> {
    acp::get_voice_settings(app, Arc::clone(&state)).await
}

#[tauri::command]
async fn save_voice_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    api_key: String,
    voice_id: String,
    model_id: String,
) -> Result<acp::VoiceSettings, String> {
    acp::save_voice_settings(app, Arc::clone(&state), api_key, voice_id, model_id).await
}

#[tauri::command]
async fn speak_system_text(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    speech_id: String,
    text: String,
) -> Result<(), String> {
    acp::speak_system_text(app, Arc::clone(&state), speech_id, text).await
}

#[tauri::command]
async fn stop_system_speech(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<(), String> {
    acp::stop_system_speech(app, Arc::clone(&state)).await
}

#[tauri::command]
async fn synthesize_voice(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    text: String,
) -> Result<Vec<u8>, String> {
    acp::synthesize_voice(app, Arc::clone(&state), text).await
}

#[tauri::command]
async fn get_vrm_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<acp::VrmSettings, String> {
    acp::get_vrm_settings(app, Arc::clone(&state)).await
}

#[tauri::command]
async fn save_vrm_settings(
    app: tauri::AppHandle,
    api_key: String,
) -> Result<acp::VrmSettings, String> {
    acp::save_vrm_settings(app, api_key).await
}

#[tauri::command]
async fn start_vrm_generation(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    image_path: String,
) -> Result<acp::VrmGenerationStarted, String> {
    acp::start_vrm_generation(app, Arc::clone(&state), image_path).await
}

#[tauri::command]
async fn import_vrm_avatar(app: tauri::AppHandle, file_path: String) -> Result<String, String> {
    acp::import_vrm_avatar(app, file_path).await
}

#[tauri::command]
async fn get_vrm_generation_status(
    app: tauri::AppHandle,
    job_id: String,
) -> Result<acp::VrmGenerationStatus, String> {
    acp::get_vrm_generation_status(app, job_id).await
}

#[tauri::command]
async fn list_sessions(
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<Vec<acp::SessionSummary>, String> {
    acp::list_sessions(Arc::clone(&state)).await
}

#[tauri::command]
async fn create_session(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    workspace: String,
) -> Result<acp::SessionSummary, String> {
    acp::create_session(app, Arc::clone(&state), workspace).await
}

#[tauri::command]
async fn close_session(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    session_id: String,
) -> Result<(), String> {
    acp::close_session(app, Arc::clone(&state), session_id).await
}

#[tauri::command]
async fn select_session(
    state: tauri::State<'_, Arc<AppState>>,
    session_id: String,
) -> Result<acp::SessionSummary, String> {
    acp::select_session(Arc::clone(&state), session_id).await
}

#[tauri::command]
async fn get_messages(
    state: tauri::State<'_, Arc<AppState>>,
    session_id: String,
) -> Result<Vec<db::UiMessage>, String> {
    acp::get_messages(Arc::clone(&state), session_id).await
}

#[tauri::command]
async fn run_prompt(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    session_id: String,
    prompt: String,
) -> Result<(), String> {
    acp::run_prompt(app, Arc::clone(&state), session_id, prompt).await
}

#[tauri::command]
async fn discover_openrouter_models() -> Result<providers::CatalogSummary, String> {
    let models = providers::fetch_openrouter_catalog().await?;
    Ok(providers::summarize(models))
}

#[tauri::command]
async fn list_provider_connections(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<Vec<providers::ProviderConnection>, String> {
    let mut connections = providers::list_connections(state.db()?).await?;
    let has_openrouter = providers::has_secret(&app, providers::OPENROUTER_KEY_ACCOUNT).await;
    for connection in &mut connections {
        connection.has_key = match connection.kind {
            providers::ProviderKind::Openrouter => has_openrouter,
            _ => false,
        };
    }
    Ok(connections)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn save_provider_connection(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    id: Option<String>,
    kind: String,
    label: String,
    base_url: String,
    model_id: Option<String>,
    api_key: Option<String>,
) -> Result<providers::ProviderConnection, String> {
    let kind = providers::ProviderKind::parse(&kind)?;
    let id = match id
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        Some(existing) => existing,
        None => db::new_id("provider"),
    };

    if let Some(key) = api_key
        && !key.trim().is_empty()
    {
        let account = match kind {
            providers::ProviderKind::Openrouter => providers::OPENROUTER_KEY_ACCOUNT,
            _ => return Err("This provider does not support key storage yet.".to_string()),
        };
        providers::save_secret(&app, account, &key).await?;
    }

    let mut connection = providers::upsert_connection(
        state.db()?,
        &id,
        kind,
        &label,
        &base_url,
        model_id.as_deref(),
    )
    .await?;
    connection.has_key = providers::has_secret(&app, providers::OPENROUTER_KEY_ACCOUNT).await
        && matches!(kind, providers::ProviderKind::Openrouter);
    Ok(connection)
}

#[tauri::command]
async fn delete_provider_connection(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    id: String,
) -> Result<bool, String> {
    let removed = providers::delete_connection(state.db()?, &id).await?;
    if removed {
        let remaining = providers::list_connections(state.db()?).await?;
        let still_openrouter = remaining
            .iter()
            .any(|connection| matches!(connection.kind, providers::ProviderKind::Openrouter));
        if !still_openrouter {
            let _ = providers::delete_secret(&app, providers::OPENROUTER_KEY_ACCOUNT).await;
        }
    }
    Ok(removed)
}

#[tauri::command]
async fn test_openrouter_key(
    app: tauri::AppHandle,
) -> Result<providers::OpenRouterKeyStatus, String> {
    let key = providers::read_secret(&app, providers::OPENROUTER_KEY_ACCOUNT)
        .await?
        .ok_or_else(|| {
            "Add an OpenRouter API key first. It is stored in the OS keyring.".to_string()
        })?;
    providers::verify_openrouter_key(&key).await
}

#[tauri::command]
async fn detect_local_runtime() -> Result<ollama::LocalRuntime, String> {
    Ok(acp::detect_local_runtime().await)
}

#[tauri::command]
async fn start_local_runtime() -> Result<ollama::LocalRuntime, String> {
    acp::start_local_runtime().await
}

#[tauri::command]
async fn create_companion_session(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<acp::SessionSummary, String> {
    acp::create_companion_session(app, Arc::clone(&state)).await
}

#[tauri::command]
async fn run_companion_chat(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    session_id: String,
    prompt: String,
) -> Result<(), String> {
    acp::run_companion_chat(app, Arc::clone(&state), session_id, prompt).await
}

#[tauri::command]
fn cancel_prompt(state: tauri::State<'_, Arc<AppState>>) -> Result<bool, String> {
    acp::cancel_prompt(Arc::clone(&state))
}

#[tauri::command]
fn resolve_permission(
    state: tauri::State<'_, Arc<AppState>>,
    request_id: String,
    option_id: String,
) -> Result<(), String> {
    acp::resolve_permission(Arc::clone(&state), request_id, option_id)
}

#[tauri::command]
async fn get_active_companion_profile(
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<Option<acp::CompanionProfile>, String> {
    acp::get_active_companion_profile(Arc::clone(&state)).await
}

#[tauri::command]
async fn set_active_companion_profile(
    state: tauri::State<'_, Arc<AppState>>,
    profile_id: Option<String>,
) -> Result<Option<acp::CompanionProfile>, String> {
    acp::set_active_companion_profile(Arc::clone(&state), profile_id).await
}

#[tauri::command]
async fn list_companion_profiles(
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<Vec<acp::CompanionProfile>, String> {
    acp::list_companion_profiles(Arc::clone(&state)).await
}

#[tauri::command]
async fn create_companion_profile(
    state: tauri::State<'_, Arc<AppState>>,
    profile: acp::CompanionProfileInput,
) -> Result<acp::CompanionProfile, String> {
    acp::create_companion_profile(Arc::clone(&state), profile).await
}

#[tauri::command]
async fn update_companion_profile(
    state: tauri::State<'_, Arc<AppState>>,
    profile_id: String,
    profile: acp::CompanionProfileInput,
) -> Result<acp::CompanionProfile, String> {
    acp::update_companion_profile(Arc::clone(&state), profile_id, profile).await
}

#[tauri::command]
async fn assign_companion_avatar(
    state: tauri::State<'_, Arc<AppState>>,
    profile_id: String,
    avatar_path: String,
) -> Result<acp::CompanionProfile, String> {
    acp::assign_companion_avatar(Arc::clone(&state), profile_id, avatar_path).await
}

#[tauri::command]
async fn delete_companion_profile(
    state: tauri::State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<(), String> {
    acp::delete_companion_profile(Arc::clone(&state), profile_id).await
}

pub fn run() {
    let app_state = Arc::new(AppState::default());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_keyring_store::init())
        .manage(app_state.clone())
        .setup(move |app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|error| format!("Could not locate Miyori's data directory: {error}"))?;

            let handle = app.handle().clone();
            let state = Arc::clone(&app_state);
            tauri::async_runtime::spawn(async move {
                match db::connect(&data_dir).await {
                    Ok(pool) => {
                        if let Err(error) = state.init_db(pool) {
                            eprintln!("{error}");
                        }
                    }
                    Err(error) => {
                        eprintln!("{error}");
                        let _ =
                            handle.emit("miyori:error", serde_json::json!({ "message": error }));
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            detect_goose,
            get_agent_settings,
            save_remote_agent_settings,
            use_local_agent_runtime,
            test_agent_connection,
            get_voice_settings,
            save_voice_settings,
            synthesize_voice,
            speak_system_text,
            stop_system_speech,
            get_vrm_settings,
            save_vrm_settings,
            start_vrm_generation,
            get_vrm_generation_status,
            import_vrm_avatar,
            list_sessions,
            create_session,
            close_session,
            select_session,
            get_messages,
            discover_openrouter_models,
            list_provider_connections,
            save_provider_connection,
            delete_provider_connection,
            test_openrouter_key,
            run_prompt,
            run_companion_chat,
            detect_local_runtime,
            start_local_runtime,
            create_companion_session,
            cancel_prompt,
            resolve_permission,
            list_companion_profiles,
            create_companion_profile,
            update_companion_profile,
            assign_companion_avatar,
            delete_companion_profile,
            get_active_companion_profile,
            set_active_companion_profile
        ])
        .build(tauri::generate_context!())
        .expect("error while building Miyori")
        .run(move |app_handle, event| {
            if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. }) {
                let state = app_handle.state::<Arc<AppState>>();
                state.shutdown();
            }
        });
}

mod acp;
mod db;

use std::sync::Arc;

use tauri::{Emitter, Manager, RunEvent};

pub use acp::AppState;

#[tauri::command]
async fn detect_goose() -> acp::GooseStatus {
    acp::detect_goose()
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

pub fn run() {
    let app_state = Arc::new(AppState::default());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
            list_sessions,
            create_session,
            close_session,
            select_session,
            get_messages,
            run_prompt,
            cancel_prompt,
            resolve_permission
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

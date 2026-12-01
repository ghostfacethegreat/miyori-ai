mod acp;

use std::sync::Mutex;
use tokio::sync::mpsc;

#[derive(Default)]
pub struct AppState {
    cancel_tx: Mutex<Option<mpsc::UnboundedSender<()>>>,
}

#[tauri::command]
async fn detect_goose() -> acp::GooseStatus {
    acp::detect_goose()
}

#[tauri::command]
async fn run_prompt(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    prompt: String,
    working_directory: String,
) -> Result<(), String> {
    let prompt = acp::validate_prompt(&prompt)?;
    let workspace = acp::validate_workspace(&working_directory)?;
    let (cancel_tx, cancel_rx) = mpsc::unbounded_channel();

    {
        let mut active = state
            .cancel_tx
            .lock()
            .map_err(|_| "Miyori's task state is unavailable".to_string())?;
        if active.is_some() {
            return Err("A Miyori request is already running".to_string());
        }
        *active = Some(cancel_tx);
    }

    let result = acp::run_goose_prompt(app.clone(), prompt, workspace, cancel_rx).await;

    if let Ok(mut active) = state.cancel_tx.lock() {
        *active = None;
    }

    result
}

#[tauri::command]
fn cancel_prompt(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    let active = state
        .cancel_tx
        .lock()
        .map_err(|_| "Miyori's task state is unavailable".to_string())?;
    Ok(active
        .as_ref()
        .is_some_and(|sender| sender.send(()).is_ok()))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            detect_goose,
            run_prompt,
            cancel_prompt
        ])
        .run(tauri::generate_context!())
        .expect("error while running Miyori");
}

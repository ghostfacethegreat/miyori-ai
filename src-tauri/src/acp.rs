use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::util::MatchDispatch;
use agent_client_protocol::v1::schema::{
    ContentBlock, ContentChunk, InitializeRequest, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, SessionNotification, SessionUpdate,
};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Client, v1::SessionMessage};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc::UnboundedReceiver;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GooseStatus {
    pub available: bool,
    pub executable_path: Option<String>,
    pub version: Option<String>,
    pub message: String,
}

#[derive(Clone, Serialize)]
struct StreamEvent<'a> {
    text: &'a str,
}

#[derive(Clone, Serialize)]
struct ErrorEvent<'a> {
    message: &'a str,
}

#[derive(Clone, Serialize)]
struct AgentUpdateEvent {
    update: serde_json::Value,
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

    let mut checked = HashSet::new();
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

pub async fn run_goose_prompt(
    app: AppHandle,
    prompt: String,
    workspace: PathBuf,
    mut cancel_rx: UnboundedReceiver<()>,
) -> Result<(), String> {
    let (goose_path, _) = find_goose_binary()?;
    let agent = AcpAgent::new(AcpAgentConfig::new(goose_path).arg("acp"));

    let permission_app = app.clone();
    let event_app = app.clone();
    let result = Client
        .v1()
        .name("miyori-desktop")
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _connection| {
                let payload = serde_json::to_value(&request).unwrap_or(serde_json::Value::Null);
                let _ = permission_app.emit("miyori:permission-required", payload);
                // Fail closed until the explicit approval UI is implemented.
                responder.respond(RequestPermissionResponse::new(
                    RequestPermissionOutcome::Cancelled,
                ))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(agent, async |connection| {
            connection
                .send_request(InitializeRequest::new(ProtocolVersion::V1))
                .block_task()
                .await?;

            let setup = connection
                .build_session(&workspace)
                .block_task()
                .start_session()
                .await?;
            let mut session = setup.session;
            session.send_prompt(prompt)?;
            let cancellation_connection = session.connection().clone();
            let session_id = session.session_id().clone();

            loop {
                tokio::select! {
                    update = session.read_update() => {
                        match update? {
                            SessionMessage::Message(dispatch) => {
                                let stream_app = event_app.clone();
                                MatchDispatch::new(dispatch.into_raw())
                                    .if_notification(async move |notification: SessionNotification| {
                                        match &notification.update {
                                            SessionUpdate::AgentMessageChunk(ContentChunk {
                                                content: ContentBlock::Text(text),
                                                ..
                                            }) => {
                                                let _ = stream_app.emit(
                                                    "miyori:stream",
                                                    StreamEvent { text: &text.text },
                                                );
                                            }
                                            other => {
                                                let payload = serde_json::to_value(other)
                                                    .unwrap_or(serde_json::Value::Null);
                                                let _ = stream_app.emit(
                                                    "miyori:agent-update",
                                                    AgentUpdateEvent { update: payload },
                                                );
                                            }
                                        }
                                        Ok(())
                                    })
                                    .await
                                    .otherwise_ignore()?;
                            }
                            SessionMessage::PromptResponse(response) => {
                                response?;
                                break;
                            }
                            other => {
                                let summary = match other {
                                    SessionMessage::Message(_) => "message",
                                    SessionMessage::PromptResponse(_) => "prompt_response",
                                    _ => "unsupported_session_message",
                                };
                                let _ = event_app.emit(
                                    "miyori:agent-update",
                                    AgentUpdateEvent {
                                        update: serde_json::json!({ "kind": summary }),
                                    },
                                );
                            }
                        }
                    }
                    cancellation = cancel_rx.recv() => {
                        if cancellation.is_some() {
                            use agent_client_protocol::v1::schema::CancelNotification;
                            use agent_client_protocol::Agent;
                            cancellation_connection.send_notification_to(
                                Agent,
                                CancelNotification::new(session_id.clone()),
                            )?;
                            let _ = event_app.emit("miyori:cancelled", ());
                            // Closing the ACP connection below is the hard-stop fallback
                            // if the agent does not finish its cancellation response.
                            break;
                        }
                    }
                }
            }

            Ok(())
        })
        .await;

    match result {
        Ok(()) => {
            let _ = app.emit("miyori:finished", ());
            Ok(())
        }
        Err(error) => {
            let message = format!("Goose ACP failed: {error}");
            let _ = app.emit("miyori:error", ErrorEvent { message: &message });
            Err(message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{validate_prompt, validate_workspace};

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
}

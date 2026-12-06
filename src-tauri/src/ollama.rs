//! Local, on-device companion chat through an Ollama server.
//!
//! This is an explicit fallback for the companion conversation experience when
//! no Goose agent is configured. Goose remains the owner of agent/tool
//! execution; this module only talks to a local model the user already has.

use std::process::{Command, Stdio};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::UnboundedReceiver;

pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434";
/// Sessions created for on-device companion chat use this marker instead of a
/// filesystem workspace. It never reaches Goose.
pub const LOCAL_COMPANION_WORKSPACE: &str = "local://companion";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalModel {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalRuntime {
    pub available: bool,
    pub base_url: String,
    pub models: Vec<LocalModel>,
    pub recommended_model: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    /// Attached images as data URLs (vision turns only). Backends translate
    /// them into their own payload shapes at the boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<String>>,
}

/// Ollama expects bare base64 strings in a message's `images` field.
pub fn ollama_payload_messages(messages: &[ChatMessage]) -> Vec<serde_json::Value> {
    messages
        .iter()
        .map(|message| {
            let mut value = serde_json::json!({
                "role": message.role,
                "content": message.content,
            });
            if let Some(images) = &message.images
                && !images.is_empty()
            {
                let bare: Vec<String> = images
                    .iter()
                    .map(|image| {
                        image
                            .split_once(',')
                            .map(|(_, data)| data.to_string())
                            .unwrap_or_else(|| image.clone())
                    })
                    .collect();
                value["images"] = serde_json::Value::Array(
                    bare.into_iter().map(serde_json::Value::String).collect(),
                );
            }
            value
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct StreamOutcome {
    pub text: String,
    pub cancelled: bool,
}

pub fn base_url() -> String {
    std::env::var("MIYORI_OLLAMA_URL")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
}

#[derive(Deserialize)]
struct TagsResponse {
    #[serde(default)]
    models: Vec<TagModel>,
}

#[derive(Deserialize)]
struct TagModel {
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
}

/// Parses an `/api/tags` body, preserving the server's order and dropping
/// nameless or duplicate entries.
pub fn parse_models(body: &str) -> Vec<LocalModel> {
    let Ok(parsed) = serde_json::from_str::<TagsResponse>(body) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    parsed
        .models
        .into_iter()
        .filter_map(|model| {
            let name = model.name.trim().to_string();
            if name.is_empty() || !seen.insert(name.clone()) {
                return None;
            }
            Some(LocalModel {
                name,
                size: model.size,
            })
        })
        .collect()
}

/// Chooses a modest model first: the first verification target is an 8 GB
/// Apple Silicon Mac, so lightweight families win.
pub fn pick_recommended(models: &[LocalModel]) -> Option<String> {
    const PREFERRED: [&str; 4] = ["llama3.2", "llama3.1", "qwen2.5", "phi3"];
    for family in PREFERRED {
        if let Some(model) = models
            .iter()
            .find(|model| model.name == family || model.name.starts_with(&format!("{family}:")))
        {
            return Some(model.name.clone());
        }
    }
    models.first().map(|model| model.name.clone())
}

pub async fn probe(base: &str) -> LocalRuntime {
    let base_url = base.trim_end_matches('/').to_string();
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_millis(2500))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            return LocalRuntime {
                available: false,
                base_url,
                models: Vec::new(),
                recommended_model: None,
                message: format!("Could not prepare the local model connection: {error}"),
            };
        }
    };

    match client.get(format!("{base_url}/api/tags")).send().await {
        Ok(response) if response.status().is_success() => {
            let body = response.text().await.unwrap_or_default();
            let models = parse_models(&body);
            let recommended_model = pick_recommended(&models);
            let message = if models.is_empty() {
                "Ollama is running, but it has no models yet. Pull one with `ollama pull llama3.2`."
                    .to_string()
            } else {
                format!(
                    "On-device companion ready with {}.",
                    recommended_model
                        .as_deref()
                        .unwrap_or("a local model")
                )
            };
            LocalRuntime {
                available: !models.is_empty(),
                base_url,
                models,
                recommended_model,
                message,
            }
        }
        Ok(response) => LocalRuntime {
            available: false,
            base_url,
            models: Vec::new(),
            recommended_model: None,
            message: format!(
                "Ollama answered with HTTP {}. Restart it and try again.",
                response.status()
            ),
        },
        Err(_) => LocalRuntime {
            available: false,
            base_url,
            models: Vec::new(),
            recommended_model: None,
            message:
                "Ollama is installed but not running. Start it to chat with your companion on-device."
                    .to_string(),
        },
    }
}

fn ollama_binary() -> Option<String> {
    for candidate in ["/opt/homebrew/bin/ollama", "/usr/local/bin/ollama"] {
        if std::path::Path::new(candidate).is_file() {
            return Some(candidate.to_string());
        }
    }
    which_ollama()
}

fn which_ollama() -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("ollama");
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

/// Starts `ollama serve` in the background and waits briefly for it to answer.
/// Called only from an explicit user action in the UI.
pub async fn start_and_wait(base: &str) -> Result<LocalRuntime, String> {
    let current = probe(base).await;
    if current.available {
        return Ok(current);
    }

    let binary = ollama_binary().ok_or_else(|| {
        "Ollama was not found. Install it from https://ollama.com or start it manually.".to_string()
    })?;

    let mut command = Command::new(binary);
    command
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
        .spawn()
        .map_err(|error| format!("Could not start Ollama: {error}"))?;

    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let status = probe(base).await;
        if status.available {
            return Ok(status);
        }
    }

    Err("Ollama started but did not become ready in time. Check that it is running, then try again."
        .to_string())
}

#[derive(Deserialize)]
struct ChatChunk {
    message: Option<ChatChunkMessage>,
    #[serde(default)]
    done: bool,
    error: Option<String>,
}

#[derive(Deserialize)]
struct ChatChunkMessage {
    #[serde(default)]
    content: String,
}

pub enum ChatLine {
    Token(String),
    Done,
    Error(String),
    Ignore,
}

pub fn parse_chat_line(line: &str) -> ChatLine {
    let Ok(chunk) = serde_json::from_str::<ChatChunk>(line) else {
        return ChatLine::Ignore;
    };
    if let Some(error) = chunk.error {
        return ChatLine::Error(error);
    }
    if let Some(message) = chunk.message
        && !message.content.is_empty()
    {
        return ChatLine::Token(message.content);
    }
    if chunk.done {
        return ChatLine::Done;
    }
    ChatLine::Ignore
}

/// Streams one chat completion. The caller owns persistence and UI events.
pub async fn stream_chat(
    base: &str,
    model: &str,
    messages: &[ChatMessage],
    cancel_rx: &mut UnboundedReceiver<()>,
    mut on_token: impl FnMut(&str),
) -> Result<StreamOutcome, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|error| format!("Could not prepare the local model request: {error}"))?;

    let body = serde_json::json!({
        "model": model,
        "messages": ollama_payload_messages(messages),
        "stream": true,
        "options": {
            "temperature": 0.8,
            "num_predict": 400,
        }
    });

    let mut response = client
        .post(format!("{}/api/chat", base.trim_end_matches('/')))
        .json(&body)
        .send()
        .await
        .map_err(|error| format!("Could not reach the local model: {error}"))?;

    if !response.status().is_success() {
        let status = response.status();
        let detail = response.text().await.unwrap_or_default();
        return Err(format!(
            "The local model rejected the request (HTTP {status}). {}",
            detail.trim()
        ));
    }

    let mut outcome = StreamOutcome::default();
    let mut buffer = String::new();

    loop {
        tokio::select! {
            _ = cancel_rx.recv() => {
                outcome.cancelled = true;
                break;
            }
            chunk = response.chunk() => {
                let chunk = chunk.map_err(|error| format!("The local model stream failed: {error}"))?;
                let Some(chunk) = chunk else { break };
                buffer.push_str(&String::from_utf8_lossy(&chunk));

                while let Some(index) = buffer.find('\n') {
                    let line: String = buffer.drain(..=index).collect();
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    match parse_chat_line(line) {
                        ChatLine::Token(token) => {
                            outcome.text.push_str(&token);
                            on_token(&token);
                        }
                        ChatLine::Done => return Ok(outcome),
                        ChatLine::Error(error) => {
                            return Err(format!("The local model returned an error: {error}"));
                        }
                        ChatLine::Ignore => {}
                    }
                }
            }
        }
    }

    let trailing = buffer.trim();
    if !trailing.is_empty()
        && let ChatLine::Token(token) = parse_chat_line(trailing)
    {
        outcome.text.push_str(&token);
        on_token(&token);
    }

    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_deduplicates_models() {
        let models = parse_models(
            r#"{"models":[{"name":"llama3.2:latest","size":2019393189},{"name":"phi3:latest","size":2147483648},{"name":"llama3.2:latest","size":1},{"name":""}]}"#,
        );
        assert_eq!(
            models,
            vec![
                LocalModel {
                    name: "llama3.2:latest".to_string(),
                    size: 2_019_393_189
                },
                LocalModel {
                    name: "phi3:latest".to_string(),
                    size: 2_147_483_648
                }
            ]
        );
    }

    #[test]
    fn recommends_a_lightweight_model_first() {
        let models = vec![
            LocalModel {
                name: "phi3:latest".to_string(),
                size: 1,
            },
            LocalModel {
                name: "llama3.2:latest".to_string(),
                size: 2,
            },
        ];
        assert_eq!(
            pick_recommended(&models).as_deref(),
            Some("llama3.2:latest")
        );
        assert_eq!(pick_recommended(&[]).as_deref(), None);
    }

    #[test]
    fn parses_streamed_chat_lines() {
        assert!(matches!(
            parse_chat_line(r#"{"message":{"role":"assistant","content":"hi"},"done":false}"#),
            ChatLine::Token(token) if token == "hi"
        ));
        assert!(matches!(
            parse_chat_line(r#"{"message":{"role":"assistant","content":""},"done":true}"#),
            ChatLine::Done
        ));
        assert!(matches!(
            parse_chat_line(r#"{"error":"model not found"}"#),
            ChatLine::Error(error) if error == "model not found"
        ));
        assert!(matches!(parse_chat_line("not json"), ChatLine::Ignore));
    }

    #[tokio::test]
    #[ignore = "requires a running Ollama server with a local model"]
    async fn streams_a_reply_from_a_live_ollama_server() {
        let runtime = probe(&base_url()).await;
        assert!(
            runtime.available,
            "Ollama should be running: {}",
            runtime.message
        );
        let model = runtime
            .recommended_model
            .clone()
            .expect("a local model should be installed");
        let (_cancel_tx, mut cancel_rx) = tokio::sync::mpsc::unbounded_channel();
        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Reply with exactly the word: hello".to_string(),
            images: None,
        }];
        let outcome = stream_chat(&runtime.base_url, &model, &messages, &mut cancel_rx, |_| {})
            .await
            .expect("the live stream should succeed");
        assert!(!outcome.text.trim().is_empty());
        assert!(!outcome.cancelled);
    }
}

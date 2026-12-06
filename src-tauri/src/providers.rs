//! Provider catalog and connection management.
//!
//! Miyori is free-first and never assumes a paid plan. Model lists are fetched
//! live because free availability, names and limits change frequently, so no
//! "best model" is hardcoded here.
//!
//! Secrets are never stored in SQLite. `provider_connections` keeps only a
//! reference and non-sensitive metadata; the API key lives in the OS keyring.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
#[cfg(feature = "desktop")]
use tauri_plugin_keyring_store::KeyringExt;

use crate::db;

pub const OPENROUTER_BASE_URL: &str = "https://openrouter.ai/api/v1";
pub const OPENROUTER_KEY_ACCOUNT: &str = "miyori.openrouter.api-key";
const DESCRIPTION_LIMIT: usize = 280;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    Openrouter,
    Gemini,
    Deepseek,
    Huggingface,
    Custom,
}

impl ProviderKind {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "openrouter" => Ok(Self::Openrouter),
            "gemini" => Ok(Self::Gemini),
            "deepseek" => Ok(Self::Deepseek),
            "huggingface" | "hugging_face" | "hf" => Ok(Self::Huggingface),
            "custom" | "openai-compatible" => Ok(Self::Custom),
            other => Err(format!("Unknown provider kind: {other}")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openrouter => "openrouter",
            Self::Gemini => "gemini",
            Self::Deepseek => "deepseek",
            Self::Huggingface => "huggingface",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub context_length: Option<u64>,
    /// USD per input token. `None` means the catalog did not report a usable price.
    pub prompt_price: Option<f64>,
    /// USD per output token.
    pub completion_price: Option<f64>,
    pub free: bool,
    pub supports_tools: bool,
    pub input_modalities: Vec<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConnection {
    pub id: String,
    pub kind: ProviderKind,
    pub label: String,
    pub base_url: String,
    pub model_id: Option<String>,
    pub has_key: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpenRouterKeyStatus {
    pub label: Option<String>,
    pub usage: Option<f64>,
    pub limit: Option<f64>,
    pub is_free_tier: Option<bool>,
    pub rate_limit_requests: Option<u64>,
    pub rate_limit_interval: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CatalogResponse {
    #[serde(default)]
    data: Vec<RawModel>,
}

#[derive(Debug, Deserialize)]
struct RawModel {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    context_length: Option<u64>,
    #[serde(default)]
    pricing: RawPricing,
    #[serde(default)]
    supported_parameters: Vec<String>,
    #[serde(default)]
    architecture: RawArchitecture,
}

#[derive(Debug, Default, Deserialize)]
struct RawPricing {
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    completion: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawArchitecture {
    #[serde(default)]
    input_modalities: Vec<String>,
}

/// Parses a USD-per-token string. Rejects negative, non-finite and malformed
/// values instead of guessing, because a guessed price could mislabel a paid
/// model as free.
fn parse_price(value: Option<&str>) -> Option<f64> {
    let text = value?.trim();
    if text.is_empty() {
        return None;
    }
    text.parse::<f64>()
        .ok()
        .filter(|parsed| parsed.is_finite() && *parsed >= 0.0)
}

fn collapse(text: &str, limit: usize) -> String {
    let mut out = String::with_capacity(text.len().min(limit));
    let mut last_space = false;
    for character in text.chars() {
        if character.is_whitespace() {
            if !last_space && !out.is_empty() {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(character);
            last_space = false;
        }
        if out.chars().count() >= limit {
            out.push('…');
            break;
        }
    }
    out.trim().to_string()
}

/// Parses an OpenRouter `/models` body. Duplicate IDs are dropped and entries
/// without an ID are skipped. A model is free only when both prices are known
/// and zero.
pub fn parse_openrouter_catalog(body: &str) -> Result<Vec<ModelInfo>, String> {
    let parsed: CatalogResponse = serde_json::from_str(body)
        .map_err(|error| format!("The provider returned an unreadable model catalog: {error}"))?;

    let mut seen = std::collections::HashSet::new();
    let mut models = Vec::with_capacity(parsed.data.len());
    for raw in parsed.data {
        let id = raw.id.trim().to_string();
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }

        let prompt_price = parse_price(raw.pricing.prompt.as_deref());
        let completion_price = parse_price(raw.pricing.completion.as_deref());
        let free = prompt_price == Some(0.0) && completion_price == Some(0.0);

        let mut input_modalities = raw.architecture.input_modalities;
        if input_modalities.is_empty() {
            input_modalities.push("text".to_string());
        }

        let name = if raw.name.trim().is_empty() {
            id.clone()
        } else {
            raw.name.trim().to_string()
        };

        models.push(ModelInfo {
            id,
            name,
            context_length: raw.context_length,
            prompt_price,
            completion_price,
            free,
            supports_tools: raw
                .supported_parameters
                .iter()
                .any(|parameter| parameter == "tools"),
            input_modalities,
            description: collapse(&raw.description, DESCRIPTION_LIMIT),
        });
    }
    Ok(models)
}

/// Chooses a free model without hardcoding one. Explicit `:free` variants are
/// preferred over models that merely report a zero price, because zero-priced
/// stealth/eval models are often temporary and log traffic.
pub fn pick_free_model(models: &[ModelInfo], require_tools: bool) -> Option<&ModelInfo> {
    models
        .iter()
        .filter(|model| model.free && (!require_tools || model.supports_tools))
        .max_by(|left, right| {
            let left_explicit = left.id.ends_with(":free");
            let right_explicit = right.id.ends_with(":free");
            left_explicit
                .cmp(&right_explicit)
                .then_with(|| left.supports_tools.cmp(&right.supports_tools))
                .then_with(|| left.context_length.cmp(&right.context_length))
                // Final tie-break on ID keeps the choice deterministic.
                .then_with(|| right.id.cmp(&left.id))
        })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSummary {
    pub models: Vec<ModelInfo>,
    pub free_count: usize,
    pub fetched_at: i64,
    pub recommended_free_model: Option<String>,
}

pub fn summarize(models: Vec<ModelInfo>) -> CatalogSummary {
    let free_count = models.iter().filter(|model| model.free).count();
    let recommended_free_model = pick_free_model(&models, false).map(|model| model.id.clone());
    CatalogSummary {
        models,
        free_count,
        fetched_at: db::now_ms(),
        recommended_free_model,
    }
}

pub async fn fetch_openrouter_catalog() -> Result<Vec<ModelInfo>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| format!("Could not prepare the catalog request: {error}"))?;

    let response = client
        .get(format!("{OPENROUTER_BASE_URL}/models"))
        .send()
        .await
        .map_err(|error| format!("Could not reach OpenRouter: {error}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "OpenRouter answered with HTTP {} while loading models.",
            response.status()
        ));
    }

    let body = response
        .text()
        .await
        .map_err(|error| format!("Could not read the OpenRouter catalog: {error}"))?;
    parse_openrouter_catalog(&body)
}

/// Verifies a user-supplied key with a harmless, read-only account request.
pub async fn verify_openrouter_key(key: &str) -> Result<OpenRouterKeyStatus, String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err("Enter an OpenRouter API key first.".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| format!("Could not prepare the key check: {error}"))?;

    let response = client
        .get(format!("{OPENROUTER_BASE_URL}/key"))
        .bearer_auth(trimmed)
        .send()
        .await
        .map_err(|error| format!("Could not reach OpenRouter: {error}"))?;

    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("OpenRouter rejected that key. Check it and try again.".to_string());
    }
    if !response.status().is_success() {
        return Err(format!(
            "OpenRouter answered with HTTP {} while checking the key.",
            response.status()
        ));
    }

    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|error| format!("OpenRouter returned an unreadable key response: {error}"))?;
    let data = &body["data"];
    Ok(OpenRouterKeyStatus {
        label: data["label"].as_str().map(str::to_string),
        usage: data["usage"].as_f64(),
        limit: data["limit"].as_f64(),
        is_free_tier: data["is_free_tier"].as_bool(),
        rate_limit_requests: data["rate_limit"]["requests"].as_u64(),
        rate_limit_interval: data["rate_limit"]["interval"].as_str().map(str::to_string),
    })
}

/// Stores a provider secret in the OS keyring. Secrets never touch SQLite.
#[cfg(feature = "desktop")]
pub async fn save_secret(
    app: &tauri::AppHandle,
    account: &str,
    secret: &str,
) -> Result<(), String> {
    if secret.trim().is_empty() {
        return Err("Enter an API key first.".to_string());
    }
    let store = app.keyring().store.clone();
    let account = account.to_string();
    let secret = secret.trim().to_string();
    tauri::async_runtime::spawn_blocking(move || store.set_password(&account, &secret))
        .await
        .map_err(|error| format!("Could not reach the OS credential store: {error}"))?
        .map_err(|error| format!("Could not save the provider key: {error}"))
}

#[cfg(feature = "desktop")]
pub async fn read_secret(app: &tauri::AppHandle, account: &str) -> Result<Option<String>, String> {
    let store = app.keyring().store.clone();
    let account = account.to_string();
    tauri::async_runtime::spawn_blocking(move || store.get_password(&account))
        .await
        .map_err(|error| format!("Could not reach the OS credential store: {error}"))?
        .map_err(|error| format!("Could not read the provider key: {error}"))
}

#[cfg(feature = "desktop")]
pub async fn has_secret(app: &tauri::AppHandle, account: &str) -> bool {
    matches!(read_secret(app, account).await, Ok(Some(value)) if !value.trim().is_empty())
}

#[cfg(feature = "desktop")]
pub async fn delete_secret(app: &tauri::AppHandle, account: &str) -> Result<(), String> {
    let store = app.keyring().store.clone();
    let account = account.to_string();
    tauri::async_runtime::spawn_blocking(move || store.delete(&account))
        .await
        .map_err(|error| format!("Could not reach the OS credential store: {error}"))?
        .map_err(|error| format!("Could not delete the provider key: {error}"))
}

pub fn validate_base_url(value: &str) -> Result<String, String> {
    let trimmed = value.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Enter the provider's API base URL.".to_string());
    }
    let parsed =
        reqwest::Url::parse(trimmed).map_err(|_| "Enter a valid provider base URL.".to_string())?;
    let host = parsed.host_str().unwrap_or_default();
    let local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    if parsed.scheme() != "https" && !(local && parsed.scheme() == "http") {
        return Err(
            "Provider URLs must use HTTPS. Plain HTTP is allowed only for localhost endpoints."
                .to_string(),
        );
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Do not put credentials in the provider URL. Use the key field.".to_string());
    }
    Ok(parsed.to_string().trim_end_matches('/').to_string())
}

pub async fn list_connections(pool: &SqlitePool) -> Result<Vec<ProviderConnection>, String> {
    let rows = sqlx::query_as::<_, (String, String, String, String, Option<String>, i64, i64)>(
        "SELECT id, kind, label, base_url, model_id, created_at, updated_at \
         FROM provider_connections ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|error| format!("Could not load provider connections: {error}"))?;

    rows.into_iter()
        .map(
            |(id, kind, label, base_url, model_id, created_at, updated_at)| {
                Ok(ProviderConnection {
                    kind: ProviderKind::parse(&kind)?,
                    id,
                    label,
                    base_url,
                    model_id,
                    has_key: false,
                    created_at,
                    updated_at,
                })
            },
        )
        .collect()
}

pub async fn upsert_connection(
    pool: &SqlitePool,
    id: &str,
    kind: ProviderKind,
    label: &str,
    base_url: &str,
    model_id: Option<&str>,
) -> Result<ProviderConnection, String> {
    let label = label.trim();
    if label.is_empty() {
        return Err("Give this connection a short name.".to_string());
    }
    if label.chars().count() > 64 {
        return Err("Connection names must be 64 characters or fewer.".to_string());
    }
    let base_url = validate_base_url(base_url)?;
    let now = db::now_ms();

    sqlx::query(
        "INSERT INTO provider_connections (id, kind, label, base_url, model_id, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET kind = excluded.kind, label = excluded.label, \
         base_url = excluded.base_url, model_id = excluded.model_id, updated_at = excluded.updated_at",
    )
    .bind(id)
    .bind(kind.as_str())
    .bind(label)
    .bind(&base_url)
    .bind(model_id)
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not save the provider connection: {error}"))?;

    let created_at: i64 =
        sqlx::query_scalar("SELECT created_at FROM provider_connections WHERE id = ?")
            .bind(id)
            .fetch_one(pool)
            .await
            .map_err(|error| format!("Could not read the saved connection: {error}"))?;

    Ok(ProviderConnection {
        id: id.to_string(),
        kind,
        label: label.to_string(),
        base_url,
        model_id: model_id.map(str::to_string),
        has_key: false,
        created_at,
        updated_at: now,
    })
}

pub async fn get_connection(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<ProviderConnection>, String> {
    Ok(list_connections(pool)
        .await?
        .into_iter()
        .find(|connection| connection.id == id))
}

/// One key per connection, except OpenRouter, whose single account key is
/// shared with the legacy desktop settings.
pub fn secret_account(kind: ProviderKind, connection_id: &str) -> String {
    match kind {
        ProviderKind::Openrouter => OPENROUTER_KEY_ACCOUNT.to_string(),
        _ => format!("miyori.provider.{connection_id}"),
    }
}

pub async fn delete_connection(pool: &SqlitePool, id: &str) -> Result<bool, String> {
    let result = sqlx::query("DELETE FROM provider_connections WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not delete the provider connection: {error}"))?;
    Ok(result.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, free: bool, tools: bool, context: u64) -> ModelInfo {
        ModelInfo {
            id: id.to_string(),
            name: id.to_string(),
            context_length: Some(context),
            prompt_price: Some(if free { 0.0 } else { 0.000001 }),
            completion_price: Some(if free { 0.0 } else { 0.000002 }),
            free,
            supports_tools: tools,
            input_modalities: vec!["text".to_string()],
            description: String::new(),
        }
    }

    #[test]
    fn parses_free_and_paid_models_from_a_catalog() {
        let body = r#"{
          "data": [
            {"id": "acme/free-chat:free", "name": "Free Chat", "context_length": 131072,
             "pricing": {"prompt": "0", "completion": "0"},
             "supported_parameters": ["tools", "temperature"],
             "architecture": {"input_modalities": ["text", "image"]},
             "description": "A free\n model."},
            {"id": "acme/paid-pro", "name": "Paid Pro", "context_length": 200000,
             "pricing": {"prompt": "0.000001", "completion": "0.000002"},
             "supported_parameters": ["tools"]}
          ]
        }"#;
        let models = parse_openrouter_catalog(body).expect("catalog should parse");
        assert_eq!(models.len(), 2);

        let free = &models[0];
        assert!(free.free);
        assert!(free.supports_tools);
        assert_eq!(free.input_modalities, vec!["text", "image"]);
        assert_eq!(free.description, "A free model.");

        let paid = &models[1];
        assert!(!paid.free);
        assert_eq!(paid.prompt_price, Some(0.000001));
        assert_eq!(paid.input_modalities, vec!["text"]);
    }

    #[test]
    fn unknown_pricing_is_never_treated_as_free() {
        let body = r#"{"data": [
          {"id": "acme/unknown", "pricing": {"prompt": "0"}},
          {"id": "acme/garbage", "pricing": {"prompt": "n/a", "completion": "0"}}
        ]}"#;
        let models = parse_openrouter_catalog(body).expect("catalog should parse");
        assert_eq!(models.len(), 2);
        assert!(!models[0].free, "a missing completion price is not free");
        assert!(!models[1].free, "an unparseable price is not free");
    }

    #[test]
    fn drops_duplicates_and_nameless_entries() {
        let body = r#"{"data": [
          {"id": "acme/one", "pricing": {"prompt": "0", "completion": "0"}},
          {"id": "acme/one", "pricing": {"prompt": "1", "completion": "1"}},
          {"id": "   ", "pricing": {"prompt": "0", "completion": "0"}}
        ]}"#;
        let models = parse_openrouter_catalog(body).expect("catalog should parse");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "acme/one");
        assert!(models[0].free, "the first occurrence wins");
    }

    #[test]
    fn rejects_unreadable_catalogs() {
        assert!(parse_openrouter_catalog("not json").is_err());
    }

    #[test]
    fn prefers_explicit_free_variants_and_tool_support() {
        let models = vec![
            model("zero/price", true, true, 1_000_000),
            model("acme/free-chat:free", true, false, 32_000),
            model("paid/pro", false, true, 2_000_000),
        ];
        assert_eq!(
            pick_free_model(&models, false).map(|m| m.id.as_str()),
            Some("acme/free-chat:free")
        );
        assert_eq!(
            pick_free_model(&models, true).map(|m| m.id.as_str()),
            Some("zero/price"),
            "tool support is a hard requirement, so the non-tool :free variant is excluded"
        );
    }

    #[test]
    fn free_selection_is_deterministic_and_honest() {
        let models = vec![
            model("b/model:free", true, true, 64_000),
            model("a/model:free", true, true, 64_000),
        ];
        assert_eq!(
            pick_free_model(&models, true).map(|m| m.id.as_str()),
            Some("a/model:free"),
            "ties resolve to the lexicographically smaller id"
        );

        let paid = vec![model("paid/only", false, true, 1_000_000)];
        assert!(pick_free_model(&paid, false).is_none());
        assert!(pick_free_model(&[], false).is_none());
    }

    #[test]
    fn summarize_counts_free_models() {
        let models = vec![
            model("a/free:free", true, true, 10),
            model("b/paid", false, true, 10),
        ];
        let summary = summarize(models);
        assert_eq!(summary.free_count, 1);
        assert_eq!(
            summary.recommended_free_model.as_deref(),
            Some("a/free:free")
        );
        assert!(summary.fetched_at > 0);
    }

    #[test]
    fn provider_urls_must_be_secure() {
        assert!(validate_base_url("https://openrouter.ai/api/v1").is_ok());
        assert!(validate_base_url("http://127.0.0.1:11434/v1").is_ok());
        assert!(validate_base_url("http://example.com/v1").is_err());
        assert!(validate_base_url("https://user:pass@example.com").is_err());
        assert!(validate_base_url("").is_err());
    }

    #[test]
    fn provider_kinds_round_trip() {
        for kind in [
            ProviderKind::Openrouter,
            ProviderKind::Gemini,
            ProviderKind::Deepseek,
            ProviderKind::Huggingface,
            ProviderKind::Custom,
        ] {
            assert_eq!(ProviderKind::parse(kind.as_str()).unwrap(), kind);
        }
        assert!(ProviderKind::parse("mystery").is_err());
    }

    #[tokio::test]
    #[ignore = "requires network access to the public OpenRouter catalog"]
    async fn live_openrouter_catalog_is_reachable() {
        let models = fetch_openrouter_catalog()
            .await
            .expect("the public catalog should load");
        assert!(models.len() > 50, "the catalog should contain many models");
        let free = models.iter().filter(|m| m.free).count();
        assert!(free > 0, "at least one free model should be listed today");
    }
}

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{FromRow, SqlitePool};

#[derive(Debug, Clone, FromRow)]
pub struct SessionRow {
    pub id: String,
    pub workspace: String,
    pub goose_session_id: Option<String>,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct UiMessage {
    pub id: String,
    pub role: String,
    pub content: String,
    pub created_at: i64,
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

pub fn new_id(prefix: &str) -> String {
    let sequence = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{}-{sequence:08x}", now_ms(),)
}

pub async fn connect(data_dir: &Path) -> Result<SqlitePool, String> {
    std::fs::create_dir_all(data_dir)
        .map_err(|error| format!("Could not create Miyori's data folder: {error}"))?;

    let database_path = data_dir.join("miyori.sqlite3");
    // Build options from a filesystem path instead of a `sqlite:` URL. The macOS
    // app-data directory contains a space ("Application Support"), and naive
    // URL formatting makes SQLite fail to open the database file.
    let options = SqliteConnectOptions::new()
        .filename(&database_path)
        .create_if_missing(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .map_err(|error| format!("Could not open Miyori's database: {error}"))?;

    initialize(&pool).await?;
    Ok(pool)
}

pub async fn initialize(pool: &SqlitePool) -> Result<(), String> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .map_err(|error| format!("Could not migrate Miyori's database: {error}"))
}

pub async fn insert_session(pool: &SqlitePool, session: &SessionRow) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO sessions (id, workspace, goose_session_id, title, created_at, updated_at, last_error)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&session.id)
    .bind(&session.workspace)
    .bind(&session.goose_session_id)
    .bind(&session.title)
    .bind(session.created_at)
    .bind(session.updated_at)
    .bind(&session.last_error)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not save the session: {error}"))?;
    Ok(())
}

pub async fn get_session(pool: &SqlitePool, id: &str) -> Result<Option<SessionRow>, String> {
    sqlx::query_as::<_, SessionRow>(
        "SELECT id, workspace, goose_session_id, title, created_at, updated_at, last_error
         FROM sessions WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|error| format!("Could not load the session: {error}"))
}

pub async fn list_sessions(pool: &SqlitePool) -> Result<Vec<SessionRow>, String> {
    sqlx::query_as::<_, SessionRow>(
        "SELECT id, workspace, goose_session_id, title, created_at, updated_at, last_error
         FROM sessions ORDER BY updated_at DESC, created_at DESC, id ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|error| format!("Could not list sessions: {error}"))
}

pub async fn set_goose_session_id(
    pool: &SqlitePool,
    id: &str,
    goose_session_id: &str,
) -> Result<(), String> {
    sqlx::query("UPDATE sessions SET goose_session_id = ?, updated_at = ? WHERE id = ?")
        .bind(goose_session_id)
        .bind(now_ms())
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not save the Goose session ID: {error}"))?;
    Ok(())
}

pub async fn set_session_error(
    pool: &SqlitePool,
    id: &str,
    error: Option<&str>,
) -> Result<(), String> {
    sqlx::query("UPDATE sessions SET last_error = ?, updated_at = ? WHERE id = ?")
        .bind(error)
        .bind(now_ms())
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not save the session status: {error}"))?;
    Ok(())
}

#[allow(dead_code)]
pub async fn touch_session(pool: &SqlitePool, id: &str) -> Result<(), String> {
    sqlx::query("UPDATE sessions SET updated_at = ? WHERE id = ?")
        .bind(now_ms())
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not update the session: {error}"))?;
    Ok(())
}

pub async fn delete_session(pool: &SqlitePool, id: &str) -> Result<(), String> {
    let mut transaction = pool
        .begin()
        .await
        .map_err(|error| format!("Could not start the session delete: {error}"))?;
    sqlx::query("DELETE FROM local_ui_messages WHERE session_id = ?")
        .bind(id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| format!("Could not delete the transcript: {error}"))?;
    sqlx::query("DELETE FROM sessions WHERE id = ?")
        .bind(id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| format!("Could not delete the session: {error}"))?;
    transaction
        .commit()
        .await
        .map_err(|error| format!("Could not finish deleting the session: {error}"))
}

pub async fn insert_message(
    pool: &SqlitePool,
    id: &str,
    session_id: &str,
    role: &str,
    content: &str,
) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO local_ui_messages (id, session_id, role, content, created_at)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(session_id)
    .bind(role)
    .bind(content)
    .bind(now_ms())
    .execute(pool)
    .await
    .map_err(|error| format!("Could not save a chat message: {error}"))?;
    Ok(())
}

pub async fn list_messages(pool: &SqlitePool, session_id: &str) -> Result<Vec<UiMessage>, String> {
    sqlx::query_as::<_, UiMessage>(
        "SELECT id, role, content, created_at FROM local_ui_messages
         WHERE session_id = ? ORDER BY created_at ASC, id ASC",
    )
    .bind(session_id)
    .fetch_all(pool)
    .await
    .map_err(|error| format!("Could not load the transcript: {error}"))
}

pub async fn get_setting(pool: &SqlitePool, key: &str) -> Result<Option<String>, String> {
    sqlx::query_scalar::<_, String>("SELECT value FROM app_settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .map_err(|error| format!("Could not read Miyori setting: {error}"))
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SettingRow {
    pub key: String,
    pub value: String,
    pub updated_at: i64,
}

pub async fn list_settings(pool: &SqlitePool) -> Result<Vec<SettingRow>, String> {
    sqlx::query_as::<_, SettingRow>(
        "SELECT key, value, updated_at FROM app_settings ORDER BY key ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|error| format!("Could not list Miyori settings: {error}"))
}

pub async fn clear_agent_session_ids(pool: &SqlitePool) -> Result<(), String> {
    sqlx::query(
        "UPDATE sessions
         SET goose_session_id = NULL, last_error = 'Agent runtime changed; a new agent session will be opened', updated_at = ?
         WHERE goose_session_id IS NOT NULL",
    )
    .bind(now_ms())
    .execute(pool)
    .await
    .map_err(|error| format!("Could not reset remote agent session references: {error}"))?;
    Ok(())
}

pub async fn set_setting(pool: &SqlitePool, key: &str, value: &str) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO app_settings (key, value, updated_at) VALUES (?, ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(value)
    .bind(now_ms())
    .execute(pool)
    .await
    .map_err(|error| format!("Could not save Miyori setting: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory SQLite should connect");
        initialize(&pool)
            .await
            .expect("migrations should apply to a fresh database");
        pool
    }

    fn sample_session(id: &str) -> SessionRow {
        SessionRow {
            id: id.to_string(),
            workspace: "/tmp/miyori-test".to_string(),
            goose_session_id: None,
            title: "miyori-test".to_string(),
            created_at: 1,
            updated_at: 1,
            last_error: None,
        }
    }

    #[tokio::test]
    async fn connect_opens_a_database_in_a_directory_with_spaces() {
        let dir = std::env::temp_dir().join(format!("miyori data {}", new_id("db")));
        let pool = connect(&dir)
            .await
            .expect("a directory with spaces should host a database");

        let session = sample_session("session-with-spaces");
        insert_session(&pool, &session)
            .await
            .expect("insert should work");
        assert!(
            get_session(&pool, "session-with-spaces")
                .await
                .expect("query should work")
                .is_some()
        );

        pool.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn session_rows_round_trip() {
        let pool = test_pool().await;
        let session = sample_session("session-1");
        insert_session(&pool, &session)
            .await
            .expect("insert should work");

        let loaded = get_session(&pool, "session-1")
            .await
            .expect("query should work")
            .expect("session should exist");
        assert_eq!(loaded.workspace, session.workspace);
        assert_eq!(loaded.title, session.title);

        set_goose_session_id(&pool, "session-1", "goose-1")
            .await
            .expect("goose ID update should work");
        let loaded = get_session(&pool, "session-1")
            .await
            .expect("query should work")
            .expect("session should exist");
        assert_eq!(loaded.goose_session_id.as_deref(), Some("goose-1"));

        set_session_error(&pool, "session-1", Some("failed"))
            .await
            .expect("error update should work");
        let loaded = get_session(&pool, "session-1")
            .await
            .expect("query should work")
            .expect("session should exist");
        assert_eq!(loaded.last_error.as_deref(), Some("failed"));
    }

    #[tokio::test]
    async fn ui_messages_round_trip_and_delete_with_session() {
        let pool = test_pool().await;
        insert_session(&pool, &sample_session("session-2"))
            .await
            .expect("insert should work");
        insert_message(&pool, "message-1", "session-2", "user", "hello")
            .await
            .expect("message insert should work");
        insert_message(&pool, "message-2", "session-2", "assistant", "hi")
            .await
            .expect("message insert should work");

        let messages = list_messages(&pool, "session-2")
            .await
            .expect("message query should work");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[1].content, "hi");

        delete_session(&pool, "session-2")
            .await
            .expect("delete should work");
        assert!(
            get_session(&pool, "session-2")
                .await
                .expect("query should work")
                .is_none()
        );
        assert!(
            list_messages(&pool, "session-2")
                .await
                .expect("message query should work")
                .is_empty()
        );
    }
    #[tokio::test]
    async fn app_settings_round_trip() {
        let pool = test_pool().await;
        set_setting(&pool, "agent.runtime.mode", "remote")
            .await
            .expect("setting should save");
        assert_eq!(
            get_setting(&pool, "agent.runtime.mode")
                .await
                .expect("setting should load")
                .as_deref(),
            Some("remote")
        );
        set_setting(&pool, "agent.runtime.mode", "local")
            .await
            .expect("setting should update");
        assert_eq!(
            get_setting(&pool, "agent.runtime.mode")
                .await
                .expect("setting should load")
                .as_deref(),
            Some("local")
        );
    }

    #[tokio::test]
    async fn runtime_reset_keeps_transcripts_but_clears_agent_session_ids() {
        let pool = test_pool().await;
        insert_session(&pool, &sample_session("session-runtime"))
            .await
            .expect("session should insert");
        set_goose_session_id(&pool, "session-runtime", "remote-session-1")
            .await
            .expect("remote agent ID should save");
        insert_message(
            &pool,
            "message-runtime",
            "session-runtime",
            "assistant",
            "Transcript survives",
        )
        .await
        .expect("transcript should insert");

        clear_agent_session_ids(&pool)
            .await
            .expect("runtime reset should succeed");

        let session = get_session(&pool, "session-runtime")
            .await
            .expect("session should query")
            .expect("session should remain");
        assert_eq!(session.goose_session_id, None);
        assert!(
            session
                .last_error
                .as_deref()
                .unwrap_or_default()
                .contains("runtime changed")
        );
        let messages = list_messages(&pool, "session-runtime")
            .await
            .expect("messages should query");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].content, "Transcript survives");
    }
}

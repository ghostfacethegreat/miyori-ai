//! A portable, secret-free snapshot of the user's Miyori data.
//!
//! API keys are deliberately excluded: they live in the private secret store,
//! not in the database, and an export must be safe to share or back up.

use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{agents, companions, db, memory, providers, skills};

pub const FORMAT: &str = "miyori-export-v1";

pub async fn snapshot(pool: &SqlitePool) -> Result<Value, String> {
    let sessions = db::list_sessions(pool).await?;
    let mut exported_sessions = Vec::with_capacity(sessions.len());
    for session in sessions {
        let messages = db::list_messages(pool, &session.id).await?;
        exported_sessions.push(json!({
            "id": session.id,
            "workspace": session.workspace,
            "title": session.title,
            "gooseSessionId": session.goose_session_id,
            "createdAt": session.created_at,
            "updatedAt": session.updated_at,
            "lastError": session.last_error,
            "messages": messages,
        }));
    }

    let connections = providers::list_connections(pool).await?;

    Ok(json!({
        "format": FORMAT,
        "version": env!("CARGO_PKG_VERSION"),
        "exportedAt": db::now_ms(),
        "companions": companions::list(pool).await?,
        "agents": agents::list(pool).await?,
        "memories": memory::list(pool, None).await?,
        "skills": skills::list(pool).await?,
        "settings": db::list_settings(pool).await?,
        "providerConnections": connections,
        "sessions": exported_sessions,
        "note": "API keys are not included. They live in Miyori's private secret store.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn export_is_secret_free_and_includes_conversations() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("memory db");
        db::initialize(&pool).await.expect("migrations");
        db::insert_session(
            &pool,
            &db::SessionRow {
                id: "session-export".to_string(),
                workspace: "local://companion".to_string(),
                goose_session_id: None,
                title: "Export me".to_string(),
                created_at: 1,
                updated_at: 1,
                last_error: None,
            },
        )
        .await
        .expect("session");
        db::insert_message(&pool, "m1", "session-export", "user", "hello")
            .await
            .expect("message");
        db::set_setting(&pool, "ui.theme", "quiet")
            .await
            .expect("setting");

        let snapshot = snapshot(&pool).await.expect("snapshot");
        assert_eq!(snapshot["format"], FORMAT);
        assert_eq!(snapshot["sessions"][0]["messages"][0]["content"], "hello");
        assert_eq!(snapshot["settings"][0]["key"], "ui.theme");
        assert!(snapshot["note"].as_str().unwrap().contains("API keys"));
        assert!(!snapshot.to_string().contains("api-key"));
    }
}

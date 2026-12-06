//! Persistent, inspectable memory.
//!
//! Memory is scoped so a companion or agent can remember something without
//! leaking it into every other conversation. Every entry can be listed, edited
//! and deleted by the user.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

use crate::db;

pub const GLOBAL_SCOPE: &str = "global";
const CONTENT_LIMIT: usize = 4000;

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub scope: String,
    pub content: String,
    pub source: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryInput {
    #[serde(default = "default_scope")]
    pub scope: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub source: String,
}

fn default_scope() -> String {
    GLOBAL_SCOPE.to_string()
}

fn normalize_scope(scope: &str) -> String {
    let trimmed = scope.trim();
    if trimmed.is_empty() {
        GLOBAL_SCOPE.to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

fn validate(content: &str) -> Result<(), String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("Memory cannot be empty.".to_string());
    }
    if trimmed.chars().count() > CONTENT_LIMIT {
        return Err(format!(
            "Memory entries must be {CONTENT_LIMIT} characters or fewer."
        ));
    }
    Ok(())
}

pub async fn list(pool: &SqlitePool, scope: Option<&str>) -> Result<Vec<Memory>, String> {
    match scope.map(str::trim).filter(|value| !value.is_empty()) {
        Some(scope) => sqlx::query_as::<_, Memory>(
            "SELECT id, scope, content, source, created_at, updated_at FROM memories
             WHERE scope = ? ORDER BY updated_at DESC, created_at DESC, id ASC",
        )
        .bind(scope)
        .fetch_all(pool)
        .await
        .map_err(|error| format!("Could not list memory: {error}")),
        None => sqlx::query_as::<_, Memory>(
            "SELECT id, scope, content, source, created_at, updated_at FROM memories
             ORDER BY updated_at DESC, created_at DESC, id ASC",
        )
        .fetch_all(pool)
        .await
        .map_err(|error| format!("Could not list memory: {error}")),
    }
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Memory>, String> {
    sqlx::query_as::<_, Memory>(
        "SELECT id, scope, content, source, created_at, updated_at FROM memories WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|error| format!("Could not load memory: {error}"))
}

pub async fn create(pool: &SqlitePool, input: &MemoryInput) -> Result<Memory, String> {
    validate(&input.content)?;
    let id = db::new_id("memory");
    let now = db::now_ms();
    let source = if input.source.trim().is_empty() {
        "user"
    } else {
        input.source.trim()
    };
    sqlx::query(
        "INSERT INTO memories (id, scope, content, source, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(normalize_scope(&input.scope))
    .bind(input.content.trim())
    .bind(source)
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not save memory: {error}"))?;
    get(pool, &id)
        .await?
        .ok_or_else(|| "The memory disappeared after saving.".to_string())
}

pub async fn update(pool: &SqlitePool, id: &str, input: &MemoryInput) -> Result<Memory, String> {
    validate(&input.content)?;
    if get(pool, id).await?.is_none() {
        return Err("No memory matches that id.".to_string());
    }
    sqlx::query("UPDATE memories SET scope = ?, content = ?, updated_at = ? WHERE id = ?")
        .bind(normalize_scope(&input.scope))
        .bind(input.content.trim())
        .bind(db::now_ms())
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not update memory: {error}"))?;
    get(pool, id)
        .await?
        .ok_or_else(|| "The memory disappeared after saving.".to_string())
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, String> {
    let result = sqlx::query("DELETE FROM memories WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not delete memory: {error}"))?;
    Ok(result.rows_affected() > 0)
}

/// The prompt fragment for a conversation: global memory plus the selected
/// companion and agent scopes, capped so a large memory store cannot crowd out
/// the actual conversation.
pub async fn prompt_fragment(
    pool: &SqlitePool,
    scopes: &[String],
    limit: usize,
) -> Result<String, String> {
    let mut entries = list(pool, Some(GLOBAL_SCOPE)).await?;
    for scope in scopes {
        entries.extend(list(pool, Some(scope)).await?);
    }
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.updated_at));
    entries.truncate(limit);

    if entries.is_empty() {
        return Ok(String::new());
    }
    let mut fragment = String::from("Things you remember about the user:\n");
    for entry in entries {
        fragment.push_str(&format!("- {}\n", entry.content.replace('\n', " ")));
    }
    Ok(fragment)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("memory db");
        db::initialize(&pool).await.expect("migrations");
        pool
    }

    fn input(scope: &str, content: &str) -> MemoryInput {
        MemoryInput {
            scope: scope.to_string(),
            content: content.to_string(),
            source: "user".to_string(),
        }
    }

    #[tokio::test]
    async fn memory_crud_and_scoping() {
        let pool = pool().await;
        let global = create(&pool, &input("global", "Likes minimal design"))
            .await
            .expect("create");
        let companion = create(&pool, &input("companion:hana", "Works on ClipForge"))
            .await
            .expect("create");

        assert_eq!(list(&pool, None).await.expect("list").len(), 2);
        assert_eq!(list(&pool, Some("global")).await.expect("list").len(), 1);

        let fragment = prompt_fragment(&pool, &["companion:hana".to_string()], 10)
            .await
            .expect("fragment");
        assert!(fragment.contains("minimal design"));
        assert!(fragment.contains("ClipForge"));

        update(&pool, &global.id, &input("global", "Loves minimal design"))
            .await
            .expect("update");
        assert!(delete(&pool, &companion.id).await.expect("delete"));
        assert_eq!(list(&pool, None).await.expect("list").len(), 1);
    }

    #[tokio::test]
    async fn empty_and_oversized_memory_is_rejected() {
        let pool = pool().await;
        assert!(create(&pool, &input("global", "  ")).await.is_err());
        let huge = "x".repeat(CONTENT_LIMIT + 1);
        assert!(create(&pool, &input("global", &huge)).await.is_err());
    }
}

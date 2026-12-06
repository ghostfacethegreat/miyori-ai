//! Agents are reusable chat configurations: a name, instructions, an optional
//! model/provider preference, and a list of enabled skills.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

use crate::db;

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub skills: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInput {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub system_prompt: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub skills: String,
}

fn clean(value: &str) -> String {
    value.trim().to_string()
}

fn validate(input: &AgentInput) -> Result<(), String> {
    if clean(&input.name).is_empty() {
        return Err("Give the agent a name.".to_string());
    }
    if input.name.chars().count() > 80 {
        return Err("Agent names must be 80 characters or fewer.".to_string());
    }
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Agent>, String> {
    sqlx::query_as::<_, Agent>(
        "SELECT id, name, description, system_prompt, model, provider, skills, created_at, updated_at
         FROM agents ORDER BY updated_at DESC, created_at DESC, id ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|error| format!("Could not list agents: {error}"))
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Agent>, String> {
    sqlx::query_as::<_, Agent>(
        "SELECT id, name, description, system_prompt, model, provider, skills, created_at, updated_at
         FROM agents WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|error| format!("Could not load the agent: {error}"))
}

pub async fn create(pool: &SqlitePool, input: &AgentInput) -> Result<Agent, String> {
    validate(input)?;
    let id = db::new_id("agent");
    let now = db::now_ms();
    sqlx::query(
        "INSERT INTO agents (id, name, description, system_prompt, model, provider, skills, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(clean(&input.name))
    .bind(input.description.trim())
    .bind(input.system_prompt.trim())
    .bind(input.model.as_deref().map(str::trim).filter(|value| !value.is_empty()))
    .bind(input.provider.as_deref().map(str::trim).filter(|value| !value.is_empty()))
    .bind(input.skills.trim())
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not create the agent: {error}"))?;

    get(pool, &id)
        .await?
        .ok_or_else(|| "The agent disappeared after saving.".to_string())
}

pub async fn update(pool: &SqlitePool, id: &str, input: &AgentInput) -> Result<Agent, String> {
    validate(input)?;
    if get(pool, id).await?.is_none() {
        return Err("No agent matches that id.".to_string());
    }
    sqlx::query(
        "UPDATE agents SET name = ?, description = ?, system_prompt = ?, model = ?, provider = ?,
         skills = ?, updated_at = ? WHERE id = ?",
    )
    .bind(clean(&input.name))
    .bind(input.description.trim())
    .bind(input.system_prompt.trim())
    .bind(
        input
            .model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
    )
    .bind(
        input
            .provider
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
    )
    .bind(input.skills.trim())
    .bind(db::now_ms())
    .bind(id)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not update the agent: {error}"))?;

    get(pool, id)
        .await?
        .ok_or_else(|| "The agent disappeared after saving.".to_string())
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, String> {
    let result = sqlx::query("DELETE FROM agents WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not delete the agent: {error}"))?;
    Ok(result.rows_affected() > 0)
}

/// Instructions contributed by an agent, appended to the companion prompt.
pub async fn prompt_fragment(pool: &SqlitePool, id: &str) -> Result<String, String> {
    let Some(agent) = get(pool, id).await? else {
        return Ok(String::new());
    };
    let mut fragment = String::new();
    if !agent.description.trim().is_empty() {
        fragment.push_str(&format!("Agent role: {}\n", agent.description.trim()));
    }
    if !agent.system_prompt.trim().is_empty() {
        fragment.push_str(&format!(
            "Agent instructions:\n{}\n",
            agent.system_prompt.trim()
        ));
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

    fn input(name: &str) -> AgentInput {
        AgentInput {
            name: name.to_string(),
            description: "Reviews code".to_string(),
            system_prompt: "Be exact.".to_string(),
            model: Some("llama3.2".to_string()),
            provider: None,
            skills: "code-review".to_string(),
        }
    }

    #[tokio::test]
    async fn agent_crud_round_trips() {
        let pool = pool().await;
        let created = create(&pool, &input("Reviewer")).await.expect("create");
        assert_eq!(created.name, "Reviewer");

        let updated = update(
            &pool,
            &created.id,
            &AgentInput {
                name: "Senior Reviewer".to_string(),
                ..input("ignored")
            },
        )
        .await
        .expect("update");
        assert_eq!(updated.name, "Senior Reviewer");

        assert_eq!(list(&pool).await.expect("list").len(), 1);
        assert!(
            prompt_fragment(&pool, &created.id)
                .await
                .expect("fragment")
                .contains("Be exact.")
        );
        assert!(delete(&pool, &created.id).await.expect("delete"));
        assert!(get(&pool, &created.id).await.expect("get").is_none());
    }

    #[tokio::test]
    async fn nameless_agents_are_rejected() {
        let pool = pool().await;
        assert!(create(&pool, &input("  ")).await.is_err());
    }
}

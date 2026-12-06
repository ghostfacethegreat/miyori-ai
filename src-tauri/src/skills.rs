//! Skills are small, inspectable capabilities a conversation can opt into.
//!
//! Security model: a skill in this build is a *prompt contract* plus optional
//! configuration. Miyori never downloads and executes arbitrary code as a
//! skill. Built-in skills are compiled into the binary, and the database only
//! records which ones are enabled. Tool execution remains owned by the agent
//! runtime and its explicit permission flow.

use serde::Serialize;
use sqlx::{FromRow, SqlitePool};

use crate::db;

#[derive(Debug, Clone, Copy)]
pub struct BuiltinSkill {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub prompt: &'static str,
}

pub const BUILTINS: &[BuiltinSkill] = &[
    BuiltinSkill {
        id: "memory-notes",
        name: "Memory notes",
        description: "Suggests durable preferences for the user to save in Miyori's inspectable memory.",
        prompt: "If the user states a durable preference or fact worth remembering, mention that they can save it with the memory button. Never claim you remembered something that is not in the supplied memory.",
    },
    BuiltinSkill {
        id: "code-review",
        name: "Code review",
        description: "Reviews changes for correctness, security, and maintainability instead of style taste.",
        prompt: "When reviewing code, prioritize correctness, security, data loss, and maintainability. Cite the exact file and line, explain the failure mode, and separate verified facts from guesses.",
    },
    BuiltinSkill {
        id: "concise-replies",
        name: "Concise replies",
        description: "Keeps answers short and skimmable unless the user asks for depth.",
        prompt: "Prefer short, direct answers. Lead with the result, then the few details that matter. Expand only when the user asks.",
    },
    BuiltinSkill {
        id: "accessibility-check",
        name: "Accessibility check",
        description: "Checks interfaces for keyboard access, contrast, labels, and reduced motion.",
        prompt: "When discussing an interface, check keyboard reachability, visible focus, accessible names, color contrast, and reduced-motion behavior. Report concrete fixes.",
    },
    BuiltinSkill {
        id: "release-checklist",
        name: "Release checklist",
        description: "Turns a change into a verified release checklist with real commands.",
        prompt: "For release work, produce a checklist of commands that were actually run and their outcomes. Never mark a check passed without output as evidence.",
    },
];

pub fn builtin(id: &str) -> Option<&'static BuiltinSkill> {
    BUILTINS.iter().find(|skill| skill.id == id)
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: String,
    pub enabled: bool,
    pub config: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Adds any missing built-in skills without re-enabling ones the user disabled.
pub async fn ensure_builtins(pool: &SqlitePool) -> Result<(), String> {
    let now = db::now_ms();
    for skill in BUILTINS {
        sqlx::query(
            "INSERT INTO skills (id, name, description, source, enabled, config, created_at, updated_at)
             VALUES (?, ?, ?, 'builtin', 1, '{}', ?, ?)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description",
        )
        .bind(skill.id)
        .bind(skill.name)
        .bind(skill.description)
        .bind(now)
        .bind(now)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not register built-in skills: {error}"))?;
    }
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Skill>, String> {
    sqlx::query_as::<_, Skill>(
        "SELECT id, name, description, source, enabled, config, created_at, updated_at
         FROM skills ORDER BY enabled DESC, name ASC, id ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|error| format!("Could not list skills: {error}"))
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Skill>, String> {
    sqlx::query_as::<_, Skill>(
        "SELECT id, name, description, source, enabled, config, created_at, updated_at
         FROM skills WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|error| format!("Could not load the skill: {error}"))
}

/// Installs a built-in skill. Unknown IDs are refused: this build does not
/// execute code from an external skill registry.
pub async fn install(pool: &SqlitePool, id: &str) -> Result<Skill, String> {
    let Some(skill) = builtin(id) else {
        return Err(format!(
            "`{id}` is not a built-in skill. Miyori does not execute downloaded skill code."
        ));
    };
    let now = db::now_ms();
    sqlx::query(
        "INSERT INTO skills (id, name, description, source, enabled, config, created_at, updated_at)
         VALUES (?, ?, ?, 'builtin', 1, '{}', ?, ?)
         ON CONFLICT(id) DO UPDATE SET enabled = 1, updated_at = excluded.updated_at",
    )
    .bind(skill.id)
    .bind(skill.name)
    .bind(skill.description)
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not install the skill: {error}"))?;
    get(pool, id)
        .await?
        .ok_or_else(|| "The skill disappeared after installing.".to_string())
}

pub async fn set_enabled(pool: &SqlitePool, id: &str, enabled: bool) -> Result<Skill, String> {
    if builtin(id).is_none() {
        return Err("That skill is not available in this build.".to_string());
    }
    let result = sqlx::query("UPDATE skills SET enabled = ?, updated_at = ? WHERE id = ?")
        .bind(enabled)
        .bind(db::now_ms())
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not update the skill: {error}"))?;
    if result.rows_affected() == 0 {
        return Err("That skill is not installed.".to_string());
    }
    get(pool, id)
        .await?
        .ok_or_else(|| "The skill disappeared after saving.".to_string())
}

/// Removes a skill record. Built-ins can be reinstalled at any time.
pub async fn remove(pool: &SqlitePool, id: &str) -> Result<bool, String> {
    let result = sqlx::query("DELETE FROM skills WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not remove the skill: {error}"))?;
    Ok(result.rows_affected() > 0)
}

/// Prompt text for the enabled skills requested by an agent (or all enabled
/// skills when `ids` is empty).
pub async fn prompt_fragment(pool: &SqlitePool, ids: &[String]) -> Result<String, String> {
    let installed = list(pool).await?;
    let mut fragment = String::new();
    for skill in installed {
        if !skill.enabled {
            continue;
        }
        if !ids.is_empty() && !ids.iter().any(|id| id == &skill.id) {
            continue;
        }
        if let Some(builtin) = builtin(&skill.id) {
            fragment.push_str(&format!("[{}] {}\n", builtin.name, builtin.prompt));
        }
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
        ensure_builtins(&pool).await.expect("builtins");
        pool
    }

    #[tokio::test]
    async fn builtins_are_listed_and_toggleable() {
        let pool = pool().await;
        assert_eq!(list(&pool).await.expect("list").len(), BUILTINS.len());

        set_enabled(&pool, "code-review", false)
            .await
            .expect("disable");
        let fragment = prompt_fragment(&pool, &[]).await.expect("fragment");
        assert!(!fragment.contains("Code review"));
        assert!(fragment.contains("Concise replies"));
    }

    #[tokio::test]
    async fn only_builtin_skills_can_be_installed() {
        let pool = pool().await;
        assert!(install(&pool, "code-review").await.is_ok());
        assert!(install(&pool, "../../evil").await.is_err());
        assert!(install(&pool, "remote-code-executor").await.is_err());
    }
}

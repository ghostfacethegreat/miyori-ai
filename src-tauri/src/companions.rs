//! Companion profiles shared by the browser server, the CLI and the legacy
//! desktop shell (which keeps its own Tauri-aware wrapper).

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

use crate::{config, db};

/// Resolves a client-supplied avatar path to a file inside Miyori's avatar
/// folder. Arbitrary server paths (traversal, absolute locations outside
/// the folder) are rejected; the stored value is always the resolved path
/// inside that folder.
fn validated_avatar_path(avatar_path: Option<&str>) -> Result<Option<String>, String> {
    use std::io::Read;

    let Some(raw) = avatar_path.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let path = std::path::Path::new(raw);
    let Some(file_name) = path.file_name().and_then(|value| value.to_str()) else {
        return Err("An avatar path must name a .vrm or .glb file.".to_string());
    };
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "vrm" | "glb") {
        return Err("Avatars must be .vrm or .glb files.".to_string());
    }
    let candidate = config::data_dir().join("avatars").join(file_name);
    if !candidate.is_file() {
        return Err(format!(
            "No avatar file named {file_name} in Miyori's avatar folder. Import it first."
        ));
    }
    let mut header = [0u8; 8];
    let read = std::fs::File::open(&candidate)
        .map_err(|error| format!("Could not read the avatar file: {error}"))?
        .read(&mut header)
        .map_err(|error| format!("Could not read the avatar file: {error}"))?;
    let version = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    if read < 8 || &header[0..4] != b"glTF" || version != 2 {
        return Err("That file is not a binary glTF/VRM avatar (version 2).".to_string());
    }
    Ok(Some(candidate.to_string_lossy().into_owned()))
}

pub const ACTIVE_COMPANION_PROFILE_KEY: &str = "companion.active-profile";
const NAME_LIMIT: usize = 80;
const TEXT_LIMIT: usize = 4000;

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Companion {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub personality: String,
    pub tags: String,
    pub avatar_path: Option<String>,
    pub voice_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionInput {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub tags: String,
    #[serde(default)]
    pub avatar_path: Option<String>,
    #[serde(default)]
    pub voice_id: Option<String>,
}

fn validate(input: &CompanionInput) -> Result<(), String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err("Give the companion a name.".to_string());
    }
    if name.chars().count() > NAME_LIMIT {
        return Err(format!("Names must be {NAME_LIMIT} characters or fewer."));
    }
    for (field, value) in [
        ("tagline", &input.tagline),
        ("description", &input.description),
        ("personality", &input.personality),
        ("tags", &input.tags),
    ] {
        if value.chars().count() > TEXT_LIMIT {
            return Err(format!(
                "The {field} must be {TEXT_LIMIT} characters or fewer."
            ));
        }
    }
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Companion>, String> {
    sqlx::query_as::<_, Companion>(
        "SELECT id, name, tagline, description, personality, tags, avatar_path, voice_id, created_at, updated_at
         FROM companion_profiles ORDER BY updated_at DESC, created_at DESC, id ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|error| format!("Could not list companions: {error}"))
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Companion>, String> {
    sqlx::query_as::<_, Companion>(
        "SELECT id, name, tagline, description, personality, tags, avatar_path, voice_id, created_at, updated_at
         FROM companion_profiles WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|error| format!("Could not load the companion: {error}"))
}

pub async fn active(pool: &SqlitePool) -> Result<Option<Companion>, String> {
    let Some(id) = db::get_setting(pool, ACTIVE_COMPANION_PROFILE_KEY).await? else {
        return Ok(None);
    };
    if id.trim().is_empty() {
        return Ok(None);
    }
    let companion = get(pool, &id).await?;
    if companion.is_none() {
        db::set_setting(pool, ACTIVE_COMPANION_PROFILE_KEY, "").await?;
    }
    Ok(companion)
}

pub async fn set_active(pool: &SqlitePool, id: Option<&str>) -> Result<Option<Companion>, String> {
    match id.map(str::trim).filter(|value| !value.is_empty()) {
        Some(id) => {
            let companion = get(pool, id)
                .await?
                .ok_or_else(|| "No companion matches that id.".to_string())?;
            db::set_setting(pool, ACTIVE_COMPANION_PROFILE_KEY, &companion.id).await?;
            Ok(Some(companion))
        }
        None => {
            db::set_setting(pool, ACTIVE_COMPANION_PROFILE_KEY, "").await?;
            Ok(None)
        }
    }
}

pub async fn create(pool: &SqlitePool, input: &CompanionInput) -> Result<Companion, String> {
    validate(input)?;
    let avatar_path = validated_avatar_path(input.avatar_path.as_deref())?;
    let id = db::new_id("companion");
    let now = db::now_ms();
    sqlx::query(
        "INSERT INTO companion_profiles
             (id, name, tagline, description, personality, tags, avatar_path, voice_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(input.name.trim())
    .bind(input.tagline.trim())
    .bind(input.description.trim())
    .bind(input.personality.trim())
    .bind(input.tags.trim())
    .bind(avatar_path.as_deref())
    .bind(input.voice_id.as_deref().map(str::trim).filter(|value| !value.is_empty()))
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not create the companion: {error}"))?;

    if active(pool).await?.is_none() {
        set_active(pool, Some(&id)).await?;
    }
    get(pool, &id)
        .await?
        .ok_or_else(|| "The companion disappeared after saving.".to_string())
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    input: &CompanionInput,
) -> Result<Companion, String> {
    validate(input)?;
    let avatar_path = validated_avatar_path(input.avatar_path.as_deref())?;
    if get(pool, id).await?.is_none() {
        return Err("No companion matches that id.".to_string());
    }
    sqlx::query(
        "UPDATE companion_profiles SET name = ?, tagline = ?, description = ?, personality = ?,
         tags = ?, avatar_path = ?, voice_id = ?, updated_at = ? WHERE id = ?",
    )
    .bind(input.name.trim())
    .bind(input.tagline.trim())
    .bind(input.description.trim())
    .bind(input.personality.trim())
    .bind(input.tags.trim())
    .bind(avatar_path.as_deref())
    .bind(
        input
            .voice_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
    )
    .bind(db::now_ms())
    .bind(id)
    .execute(pool)
    .await
    .map_err(|error| format!("Could not update the companion: {error}"))?;
    get(pool, id)
        .await?
        .ok_or_else(|| "The companion disappeared after saving.".to_string())
}

pub async fn assign_avatar(
    pool: &SqlitePool,
    id: &str,
    avatar_path: Option<&str>,
) -> Result<Companion, String> {
    if get(pool, id).await?.is_none() {
        return Err("No companion matches that id.".to_string());
    }
    let avatar_path = validated_avatar_path(avatar_path)?;
    sqlx::query("UPDATE companion_profiles SET avatar_path = ?, updated_at = ? WHERE id = ?")
        .bind(avatar_path.as_deref())
        .bind(db::now_ms())
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not assign the avatar: {error}"))?;
    get(pool, id)
        .await?
        .ok_or_else(|| "The companion disappeared after saving.".to_string())
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, String> {
    if active(pool).await?.map(|companion| companion.id).as_deref() == Some(id) {
        set_active(pool, None).await?;
    }
    let result = sqlx::query("DELETE FROM companion_profiles WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|error| format!("Could not delete the companion: {error}"))?;
    Ok(result.rows_affected() > 0)
}

pub fn prompt_fragment(companion: Option<&Companion>) -> String {
    let Some(companion) = companion else {
        return String::new();
    };
    let mut fragment = format!(
        "You are {}, the user's companion inside Miyori. Stay in character.\n",
        companion.name
    );
    if !companion.tagline.trim().is_empty() {
        fragment.push_str(&format!("Tagline: {}\n", companion.tagline.trim()));
    }
    if !companion.description.trim().is_empty() {
        fragment.push_str(&format!("About: {}\n", companion.description.trim()));
    }
    if !companion.personality.trim().is_empty() {
        fragment.push_str(&format!("Personality: {}\n", companion.personality.trim()));
    }
    fragment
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

    #[tokio::test]
    async fn companion_crud_sets_the_first_profile_active() {
        let pool = pool().await;
        let created = create(
            &pool,
            &CompanionInput {
                name: "Hana".to_string(),
                tagline: "Moonlit".to_string(),
                ..CompanionInput::default()
            },
        )
        .await
        .expect("create");
        assert_eq!(
            active(&pool).await.expect("active").expect("one").id,
            created.id
        );

        let updated = update(
            &pool,
            &created.id,
            &CompanionInput {
                name: "Hana".to_string(),
                personality: "Warm".to_string(),
                ..CompanionInput::default()
            },
        )
        .await
        .expect("update");
        assert_eq!(updated.personality, "Warm");

        set_active(&pool, None).await.expect("clear");
        assert!(active(&pool).await.expect("active").is_none());
        assert!(delete(&pool, &created.id).await.expect("delete"));
    }

    #[test]
    fn avatar_paths_must_resolve_inside_the_avatar_folder() {
        let dir = tempfile::tempdir().expect("temp data dir");
        // SAFETY: tests in this crate tolerate a temporary MIYORI_DATA_DIR;
        // the value is restored below before any other assertion runs.
        unsafe { std::env::set_var("MIYORI_DATA_DIR", dir.path()) };
        let avatars = dir.path().join("avatars");
        std::fs::create_dir_all(&avatars).expect("avatars dir");
        let mut gltf = b"glTF".to_vec();
        gltf.extend_from_slice(&2u32.to_le_bytes());
        gltf.extend_from_slice(&[0u8; 16]);
        std::fs::write(avatars.join("hana.vrm"), &gltf).expect("avatar file");
        std::fs::write(avatars.join("notes.txt"), &gltf).expect("text file");

        let resolved = validated_avatar_path(Some("/anywhere/hana.vrm"))
            .expect("basename resolves into the folder");
        assert_eq!(
            resolved.as_deref(),
            Some(avatars.join("hana.vrm").to_string_lossy().as_ref())
        );
        assert_eq!(validated_avatar_path(Some("")).expect("empty"), None);
        assert_eq!(validated_avatar_path(None).expect("none"), None);
        assert!(validated_avatar_path(Some("../../etc/passwd")).is_err());
        assert!(validated_avatar_path(Some("missing.vrm")).is_err());
        assert!(validated_avatar_path(Some("notes.txt")).is_err());
        // SAFETY: see the set_var above.
        unsafe { std::env::remove_var("MIYORI_DATA_DIR") };
    }

    #[tokio::test]
    async fn nameless_companions_are_rejected() {
        let pool = pool().await;
        assert!(create(&pool, &CompanionInput::default()).await.is_err());
    }

    #[tokio::test]
    async fn prompt_includes_identity_and_personality() {
        let companion = Companion {
            id: "c1".to_string(),
            name: "Hana".to_string(),
            tagline: "Moonlit".to_string(),
            description: "A VTuber".to_string(),
            personality: "Playful".to_string(),
            tags: String::new(),
            avatar_path: None,
            voice_id: None,
            created_at: 0,
            updated_at: 0,
        };
        let prompt = prompt_fragment(Some(&companion));
        assert!(prompt.contains("Hana"));
        assert!(prompt.contains("Playful"));
        assert_eq!(prompt_fragment(None), "");
    }
}

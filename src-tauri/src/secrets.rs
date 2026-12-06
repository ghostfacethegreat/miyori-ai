//! Secret storage for the browser server and the CLI.
//!
//! The legacy desktop shell uses the OS keyring. Outside Tauri there is no
//! keyring plugin, so Miyori stores provider keys in a private JSON file with
//! `0600` permissions (never in SQLite, logs, or the repository) and always
//! lets an environment variable take precedence for servers and CI.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config;

#[derive(Debug, Default, Serialize, Deserialize)]
struct SecretFile {
    #[serde(default)]
    secrets: BTreeMap<String, String>,
}

/// Environment overrides are explicit and documented, never guessed from a
/// random variable that happens to contain a key.
fn env_override(account: &str) -> Option<String> {
    let name = match account {
        "miyori.openrouter.api-key" => "MIYORI_OPENROUTER_API_KEY".to_string(),
        "miyori.elevenlabs.api-key" => "MIYORI_ELEVENLABS_API_KEY".to_string(),
        "miyori.riggle.api-key" => "MIYORI_RIGGLE_API_KEY".to_string(),
        "miyori.remote.secret" => "MIYORI_REMOTE_SECRET".to_string(),
        other => format!(
            "MIYORI_SECRET_{}",
            other
                .chars()
                .map(|character| if character.is_ascii_alphanumeric() {
                    character.to_ascii_uppercase()
                } else {
                    '_'
                })
                .collect::<String>()
        ),
    };
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn read_file(path: &Path) -> Result<SecretFile, String> {
    match std::fs::read_to_string(path) {
        Ok(contents) => serde_json::from_str(&contents)
            .map_err(|error| format!("Miyori's secret file is unreadable: {error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(SecretFile::default()),
        Err(error) => Err(format!("Could not read Miyori's secret file: {error}")),
    }
}

fn write_file(path: &Path, file: &SecretFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create Miyori's data folder: {error}"))?;
    }
    let serialized = serde_json::to_string_pretty(file)
        .map_err(|error| format!("Could not serialize Miyori's secrets: {error}"))?;

    let temporary = path.with_extension("json.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut handle = options
        .open(&temporary)
        .map_err(|error| format!("Could not open Miyori's secret file: {error}"))?;
    handle
        .write_all(serialized.as_bytes())
        .map_err(|error| format!("Could not write Miyori's secret file: {error}"))?;
    handle
        .sync_all()
        .map_err(|error| format!("Could not flush Miyori's secret file: {error}"))?;
    drop(handle);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o600));
    }

    std::fs::rename(&temporary, path)
        .map_err(|error| format!("Could not finish saving Miyori's secret file: {error}"))
}

pub fn default_path() -> PathBuf {
    config::secrets_path()
}

pub fn set(account: &str, secret: &str) -> Result<(), String> {
    set_at(&default_path(), account, secret)
}

pub fn get(account: &str) -> Result<Option<String>, String> {
    if let Some(value) = env_override(account) {
        return Ok(Some(value));
    }
    get_at(&default_path(), account)
}

pub fn delete(account: &str) -> Result<(), String> {
    delete_at(&default_path(), account)
}

pub fn has(account: &str) -> bool {
    matches!(get(account), Ok(Some(value)) if !value.trim().is_empty())
}

/// Like [`has`], but against an explicit secrets file (used by `--data-dir`).
pub fn has_at(path: &Path, account: &str) -> bool {
    if env_override(account).is_some() {
        return true;
    }
    matches!(get_at(path, account), Ok(Some(value)) if !value.trim().is_empty())
}

pub fn set_at(path: &Path, account: &str, secret: &str) -> Result<(), String> {
    let secret = secret.trim();
    if secret.is_empty() {
        return Err("Enter an API key first.".to_string());
    }
    let mut file = read_file(path)?;
    file.secrets.insert(account.to_string(), secret.to_string());
    write_file(path, &file)
}

pub fn get_at(path: &Path, account: &str) -> Result<Option<String>, String> {
    Ok(read_file(path)?.secrets.get(account).cloned())
}

pub fn delete_at(path: &Path, account: &str) -> Result<(), String> {
    let mut file = read_file(path)?;
    if file.secrets.remove(account).is_some() {
        write_file(path, &file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_round_trip_and_stay_out_of_plain_text_lookups() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("secrets.json");

        assert_eq!(get_at(&path, "provider").expect("read"), None);
        set_at(&path, "provider", "sk-test-value").expect("save");
        assert_eq!(
            get_at(&path, "provider").expect("read").as_deref(),
            Some("sk-test-value")
        );

        let raw = std::fs::read_to_string(&path).expect("file exists");
        assert!(raw.contains("sk-test-value"));

        delete_at(&path, "provider").expect("delete");
        assert_eq!(get_at(&path, "provider").expect("read"), None);
    }

    #[cfg(unix)]
    #[test]
    fn secret_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("secrets.json");
        set_at(&path, "provider", "sk-test-value").expect("save");
        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn empty_secrets_are_rejected() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("secrets.json");
        assert!(set_at(&path, "provider", "   ").is_err());
    }
}

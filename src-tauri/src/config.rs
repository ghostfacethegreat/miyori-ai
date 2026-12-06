//! Shared paths and runtime configuration for the browser app and the CLI.

use std::path::PathBuf;

pub const APP_IDENTIFIER: &str = "com.ghostfacethegreat.miyori";
pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 8787;

/// Miyori's per-user data directory. `MIYORI_DATA_DIR` wins so tests, the CLI
/// and a self-hosted server can all point at the same database explicitly.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MIYORI_DATA_DIR").filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_IDENTIFIER);
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join(APP_IDENTIFIER);
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(data) = std::env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
            return PathBuf::from(data).join(APP_IDENTIFIER);
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_IDENTIFIER);
        }
    }

    PathBuf::from(".").join(APP_IDENTIFIER)
}

pub fn database_path() -> PathBuf {
    data_dir().join("miyori.sqlite3")
}

pub fn secrets_path() -> PathBuf {
    data_dir().join("secrets.json")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn ensure_data_dir() -> Result<PathBuf, String> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create Miyori's data folder: {error}"))?;
    Ok(dir)
}

/// Finds the browser build next to a real executable. The executable is
/// canonicalized first because the installer exposes it through a symlink in
/// `~/.local/bin`, and `bin/../dist` would otherwise point at the wrong folder.
fn dist_near_exe(exe: &std::path::Path) -> Option<PathBuf> {
    let exe = std::fs::canonicalize(exe).unwrap_or_else(|_| exe.to_path_buf());
    let parent = exe.parent()?;
    for candidate in [parent.join("dist"), parent.join("..").join("dist")] {
        if candidate.join("index.html").is_file() {
            return Some(std::fs::canonicalize(&candidate).unwrap_or(candidate));
        }
    }
    None
}

/// Where the built browser application lives. A packaged install ships `dist`
/// next to the binary; a source checkout uses the repository's `dist` folder.
pub fn web_dist_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MIYORI_WEB_DIST").filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(candidate) = dist_near_exe(&exe)
    {
        return candidate;
    }
    PathBuf::from("dist")
}

pub fn server_host() -> String {
    std::env::var("MIYORI_HOST")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_HOST.to_string())
}

pub fn server_port() -> u16 {
    std::env::var("MIYORI_PORT")
        .ok()
        .and_then(|value| value.trim().parse::<u16>().ok())
        .filter(|port| *port > 0)
        .unwrap_or(DEFAULT_PORT)
}

pub fn server_addr() -> String {
    format!("{}:{}", server_host(), server_port())
}

pub fn server_url() -> String {
    format!("http://{}", server_addr())
}

/// A non-loopback bind is a deliberate self-hosted deployment, so it must be
/// protected by a shared bearer token.
pub fn server_token() -> Option<String> {
    std::env::var("MIYORI_SERVER_TOKEN")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "::1" | "[::1]")
}

/// Whether a settings key looks like it carries a secret. Plain settings
/// live in SQLite and are readable through the API and `miyori config`;
/// credentials belong in the private secrets file (`miyori auth`). The web
/// and CLI write paths both reject these keys, and read paths redact any
/// legacy values already stored under them.
pub fn is_secret_like_setting_key(key: &str) -> bool {
    let lowered = key.to_ascii_lowercase();
    [
        "secret",
        "api-key",
        "api_key",
        "apikey",
        "token",
        "password",
        "credential",
    ]
    .iter()
    .any(|needle| lowered.contains(needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_like_setting_keys_are_detected() {
        for key in [
            "openrouter.api-key",
            "voice.api_key",
            "mySecret",
            "auth.token",
            "db-password",
            "OpenRouterCredential",
        ] {
            assert!(is_secret_like_setting_key(key), "{key}");
        }
        for key in [
            "voice.provider",
            "stage.background",
            "companion.active-profile",
        ] {
            assert!(!is_secret_like_setting_key(key), "{key}");
        }
    }

    #[test]
    fn browser_build_is_found_through_an_installer_symlink() {
        let dir = tempfile::tempdir().expect("temp dir");
        let share = dir.path().join("share").join("miyori");
        let bin = share.join("bin");
        let dist = share.join("dist");
        std::fs::create_dir_all(&bin).expect("bin");
        std::fs::create_dir_all(&dist).expect("dist");
        std::fs::write(dist.join("index.html"), "<!doctype html>").expect("index");
        let exe = bin.join("miyori");
        std::fs::write(&exe, "binary").expect("exe");

        let link = dir.path().join("bin");
        std::fs::create_dir_all(&link).expect("prefix bin");
        let link = link.join("miyori");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&exe, &link).expect("symlink");

        let expected = std::fs::canonicalize(&dist).expect("canonical dist");
        #[cfg(unix)]
        assert_eq!(
            dist_near_exe(&link).expect("dist through symlink"),
            expected
        );
        assert_eq!(dist_near_exe(&exe).expect("dist near exe"), expected);
    }
}

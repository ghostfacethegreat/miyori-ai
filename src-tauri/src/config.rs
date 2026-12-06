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

/// Where the built browser application lives. A packaged install ships `dist`
/// next to the binary; a source checkout uses the repository's `dist` folder.
pub fn web_dist_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MIYORI_WEB_DIST").filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        let candidate = parent.join("dist");
        if candidate.join("index.html").is_file() {
            return candidate;
        }
        let candidate = parent.join("..").join("dist");
        if candidate.join("index.html").is_file() {
            return candidate;
        }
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

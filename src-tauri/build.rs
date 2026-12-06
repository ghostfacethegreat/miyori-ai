fn main() {
    // The desktop shell is an optional legacy feature. The browser server and
    // CLI builds must not require Tauri's build-time configuration.
    if std::env::var_os("CARGO_FEATURE_DESKTOP").is_some() {
        tauri_build::build();
    }
}

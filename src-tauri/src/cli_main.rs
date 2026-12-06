//! Terminal entry point for Miyori.
//!
//! Run with `cargo run --bin miyori-cli -- chat` during development, or
//! `cargo install --path src-tauri --bin miyori-cli` for a `miyori-cli` binary
//! that shares the desktop app's database and companions.

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = miyori_lib::cli::run().await {
        eprintln!("miyori: {error}");
        std::process::exit(1);
    }
}

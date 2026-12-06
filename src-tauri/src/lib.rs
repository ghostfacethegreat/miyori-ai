//! Miyori's shared application services.
//!
//! The browser application and the `miyori` terminal CLI both use this library.
//! The legacy Tauri desktop shell lives behind the `desktop` feature and is not
//! part of the default build.

pub mod agents;
pub mod chat;
pub mod cli;
pub mod companions;
pub mod config;
pub mod db;
pub mod export;
pub mod memory;
pub mod ollama;
pub mod providers;
pub mod secrets;
pub mod skills;
pub mod web;

#[cfg(feature = "desktop")]
pub mod desktop;

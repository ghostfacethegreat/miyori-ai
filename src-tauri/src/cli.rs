//! The `miyori` CLI — the terminal face of the same companion platform.
//!
//! Chat turns run through the shared `chat` engine, so terminal and browser
//! conversations get identical companion, agent, skill and memory context
//! from the same SQLite database. A session started in either interface
//! shows up in both.

use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;

use serde::Deserialize;
use sqlx::{FromRow, SqlitePool};

use crate::{
    agents, chat::TurnOptions, config, db, export, memory, ollama, providers, secrets, skills, web,
};

const ACTIVE_COMPANION_PROFILE_KEY: &str = "companion.active-profile";
const DEFAULT_MODEL: &str = "llama3.2:3b";
const TITLE_LIMIT: usize = 64;

// ── Entry point ─────────────────────────────────────────────────────────────

/// Applies flag-based configuration to the environment the shared config
/// layer reads, so `--data-dir`, `--host`, `--port` and `--base-url` work for
/// `serve` and chat exactly as their `MIYORI_*` counterparts do.
fn apply_env_overrides(options: &Options) {
    // SAFETY: set once at process startup before any chat or serving work;
    // the values come straight from this process's own argv.
    unsafe {
        if let Some(dir) = &options.data_dir {
            std::env::set_var("MIYORI_DATA_DIR", dir);
        }
        if let Some(host) = &options.host {
            std::env::set_var("MIYORI_HOST", host);
        }
        if let Some(port) = options.port {
            std::env::set_var("MIYORI_PORT", port.to_string());
        }
        if let Some(url) = &options.base_url {
            std::env::set_var("MIYORI_OLLAMA_URL", url);
        }
    }
}

pub async fn run() -> Result<(), String> {
    let options = Options::parse(std::env::args().skip(1))?;
    apply_env_overrides(&options);

    if options.help {
        print_help();
        return Ok(());
    }
    if options.version {
        println!("miyori {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    // `start` and `serve` need the HTTP server rather than a direct database
    // handle, and `update` only checks the published release.
    match options.command.as_str() {
        "start" => return web::serve(true).await,
        "serve" => return web::serve(false).await,
        "update" => return update_command().await,
        _ => {}
    }

    let data_dir = options.data_dir_or_default();
    let pool = db::connect(&data_dir).await?;
    skills::ensure_builtins(&pool).await?;
    let base_url = options.base_url.clone().unwrap_or_else(ollama::base_url);

    match options.command.as_str() {
        "" | "chat" => chat(&pool, &options, &base_url).await,
        "ask" => ask(&pool, &options, &base_url).await,
        "companion" | "companions" => companion_command(&pool, &options).await,
        "sessions" => sessions_command(&pool, &options).await,
        "history" => history_command(&pool, &options).await,
        "models" => models_command(&pool, &options, &base_url).await,
        "status" => status_command(&pool, &options, &base_url).await,
        "agents" => agents_command(&pool, &options).await,
        "skills" => skills_command(&pool, &options).await,
        "memory" => memory_command(&pool, &options).await,
        "config" => config_command(&pool, &options).await,
        "auth" => auth_command(&options).await,
        "export" => export_command(&pool, &options).await,
        "doctor" => doctor_command(&pool, &options, &base_url).await,
        "version" => {
            println!("miyori {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "help" => {
            print_help();
            Ok(())
        }
        other => Err(format!(
            "Unknown command `{other}`. Run `miyori help` to see what is available."
        )),
    }
}

// ── Argument parsing ────────────────────────────────────────────────────────

#[derive(Debug, Default)]
struct Options {
    command: String,
    args: Vec<String>,
    data_dir: Option<PathBuf>,
    model: Option<String>,
    base_url: Option<String>,
    agent: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    json: bool,
    help: bool,
    version: bool,
    continuous: bool,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Options::default();
        let mut rest: Vec<String> = Vec::new();
        let mut args = args.peekable();

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--data-dir" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "`--data-dir` needs a path".to_string())?;
                    options.data_dir = Some(PathBuf::from(value));
                }
                "--model" | "-m" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "`--model` needs a model name".to_string())?;
                    options.model = Some(value);
                }
                "--base-url" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "`--base-url` needs a URL".to_string())?;
                    options.base_url = Some(value);
                }
                "--agent" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "`--agent` needs an agent id or name".to_string())?;
                    options.agent = Some(value);
                }
                "--host" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "`--host` needs a host".to_string())?;
                    options.host = Some(value);
                }
                "--port" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "`--port` needs a port number".to_string())?;
                    options.port = Some(
                        value
                            .parse::<u16>()
                            .ok()
                            .filter(|port| *port > 0)
                            .ok_or_else(|| format!("`{value}` is not a valid port"))?,
                    );
                }
                "--json" => options.json = true,
                "--continue" | "-c" => options.continuous = true,
                "--help" | "-h" => options.help = true,
                "--version" | "-V" => options.version = true,
                "--" => rest.extend(args.by_ref()),
                flag if flag.starts_with('-') && flag != "-" => {
                    // Once a subcommand is present, unknown flags belong to
                    // that subcommand (`agents create --prompt ...`). Before
                    // it, an unknown flag is a genuine typo.
                    if rest.is_empty() {
                        return Err(format!("Unknown option `{flag}`. Run `miyori help`."));
                    }
                    rest.push(flag.to_string());
                }
                positional => rest.push(positional.to_string()),
            }
        }

        if let Some(first) = rest.first() {
            options.command = first.clone();
            options.args = rest.into_iter().skip(1).collect();
        }
        Ok(options)
    }

    fn data_dir_or_default(&self) -> PathBuf {
        self.data_dir.clone().unwrap_or_else(default_data_dir)
    }

    /// Model preference: explicit flag, then environment, then the runtime's
    /// recommendation. The recommendation is filled in later by `resolve_model`.
    fn requested_model(&self) -> Option<String> {
        self.model
            .clone()
            .or_else(|| std::env::var("MIYORI_MODEL").ok())
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }
}

/// The CLI and the browser server share one data directory, so a conversation
/// started in either interface appears in both.
pub fn default_data_dir() -> PathBuf {
    config::data_dir()
}

// ── Companion data ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize, FromRow)]
struct CliCompanion {
    id: String,
    name: String,
    tagline: String,
    description: String,
    personality: String,
    tags: String,
    avatar_path: Option<String>,
    voice_id: Option<String>,
    created_at: i64,
    updated_at: i64,
}

async fn list_companions(pool: &SqlitePool) -> Result<Vec<CliCompanion>, String> {
    sqlx::query_as::<_, CliCompanion>(
        "SELECT id, name, tagline, description, personality, tags, avatar_path, voice_id,
                created_at, updated_at
         FROM companion_profiles ORDER BY updated_at DESC, created_at DESC, id ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|error| format!("Could not list companions: {error}"))
}

async fn active_companion(pool: &SqlitePool) -> Result<Option<CliCompanion>, String> {
    let Some(id) = db::get_setting(pool, ACTIVE_COMPANION_PROFILE_KEY).await? else {
        return Ok(None);
    };
    if id.trim().is_empty() {
        return Ok(None);
    }

    let profile = sqlx::query_as::<_, CliCompanion>(
        "SELECT id, name, tagline, description, personality, tags, avatar_path, voice_id,
                created_at, updated_at
         FROM companion_profiles WHERE id = ?",
    )
    .bind(&id)
    .fetch_optional(pool)
    .await
    .map_err(|error| format!("Could not load the active companion: {error}"))?;

    if profile.is_none() {
        // The profile was deleted in the app; clear the dangling pointer.
        db::set_setting(pool, ACTIVE_COMPANION_PROFILE_KEY, "").await?;
    }
    Ok(profile)
}

async fn find_companion(pool: &SqlitePool, needle: &str) -> Result<CliCompanion, String> {
    let needle = needle.trim();
    if needle.is_empty() {
        return Err("Give a companion id or name.".to_string());
    }
    let all = list_companions(pool).await?;
    if let Some(exact) = all.iter().find(|profile| profile.id == needle) {
        return Ok(exact.clone());
    }
    let matches: Vec<&CliCompanion> = all
        .iter()
        .filter(|profile| profile.name.eq_ignore_ascii_case(needle))
        .collect();
    match matches.len() {
        0 => Err(format!("No companion matches `{needle}`.")),
        1 => Ok(matches[0].clone()),
        _ => Err(format!(
            "`{needle}` matches {} companions. Use the id instead.",
            matches.len()
        )),
    }
}

// ── Sessions and turns ──────────────────────────────────────────────────────

async fn create_session(pool: &SqlitePool, title: &str) -> Result<String, String> {
    let id = db::new_id("session");
    let now = db::now_ms();
    db::insert_session(
        pool,
        &db::SessionRow {
            id: id.clone(),
            workspace: ollama::LOCAL_COMPANION_WORKSPACE.to_string(),
            goose_session_id: None,
            title: clip_title(title),
            created_at: now,
            updated_at: now,
            last_error: None,
        },
    )
    .await?;
    Ok(id)
}

async fn latest_local_session(pool: &SqlitePool) -> Result<Option<String>, String> {
    sqlx::query_scalar::<_, String>(
        "SELECT id FROM sessions WHERE workspace = ? ORDER BY updated_at DESC, created_at DESC LIMIT 1",
    )
    .bind(ollama::LOCAL_COMPANION_WORKSPACE)
    .fetch_optional(pool)
    .await
    .map_err(|error| format!("Could not find the latest session: {error}"))
}

/// Resolves `--agent <id|name>` to a stored agent's (id, name).
async fn resolve_chat_agent(
    pool: &SqlitePool,
    needle: Option<&str>,
) -> Result<Option<(String, String)>, String> {
    let Some(needle) = needle.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let all = agents::list(pool).await?;
    let matches: Vec<&agents::Agent> = match all.iter().find(|agent| agent.id == needle) {
        Some(agent) => vec![agent],
        None => all
            .iter()
            .filter(|agent| agent.name.eq_ignore_ascii_case(needle))
            .collect(),
    };
    match matches.len() {
        1 => Ok(Some((matches[0].id.clone(), matches[0].name.clone()))),
        0 => Err(format!(
            "No agent matches `{needle}`. Run `miyori agents` to list them."
        )),
        count => Err(format!(
            "`{needle}` matches {count} agents. Use the id instead."
        )),
    }
}

/// Runs one persisted turn through the shared chat engine — the same code
/// path (companion, agent, skills, memory, persistence) as the browser app.
async fn run_turn(
    pool: &SqlitePool,
    session_id: &str,
    prompt: &str,
    agent_id: Option<&str>,
    model: Option<&str>,
) -> Result<String, String> {
    // Keep the sender alive: a dropped sender closes the channel and the
    // stream loop would read that as a cancellation.
    let (_cancel_tx, mut cancel_rx) = tokio::sync::mpsc::unbounded_channel();
    let outcome = crate::chat::run_turn(
        pool,
        session_id,
        prompt,
        TurnOptions {
            agent_id,
            model,
            images: &[],
        },
        &mut cancel_rx,
        |token| {
            print!("{token}");
            let _ = io::stdout().flush();
        },
    )
    .await?;

    println!();

    if outcome.text.trim().is_empty() && !outcome.cancelled {
        return Err("The model returned an empty reply.".to_string());
    }
    Ok(outcome.text)
}

// ── Chat ────────────────────────────────────────────────────────────────────

async fn chat(pool: &SqlitePool, options: &Options, base_url: &str) -> Result<(), String> {
    let mut companion = active_companion(pool).await?;
    let mut model = resolve_model(base_url, options.requested_model()).await?;
    let agent = resolve_chat_agent(pool, options.agent.as_deref()).await?;

    let title = companion
        .as_ref()
        .map(|profile| format!("Chat with {}", profile.name))
        .unwrap_or_else(|| "Terminal chat".to_string());
    let mut session_id = create_session(pool, &title).await?;

    print_banner(companion.as_ref(), &model, base_url, &session_id);
    if let Some((_, name)) = &agent {
        println!("{}agent: {}{}", dim(), name, reset());
    }

    loop {
        print!("{}you ›{} ", paint("38;5;183", ""), reset());
        let _ = io::stdout().flush();

        let Some(line) = read_line().await? else {
            break;
        };
        let input = line.trim();
        if input.is_empty() {
            continue;
        }

        if let Some(command) = input.strip_prefix('/') {
            match handle_slash_command(
                pool,
                command,
                &mut companion,
                &mut model,
                base_url,
                &mut session_id,
            )
            .await?
            {
                SlashOutcome::Continue => continue,
                SlashOutcome::Exit => break,
            }
        }

        if companion.is_none() {
            println!(
                "{}No companion is active. Use /companions to list one, or /companion <id>.{}",
                dim(),
                reset()
            );
        }

        print!("{}", paint("38;5;183", &display_name(companion.as_ref())));
        print!(" › ");
        let _ = io::stdout().flush();

        if let Err(error) = run_turn(
            pool,
            &session_id,
            input,
            agent.as_ref().map(|agent| agent.0.as_str()),
            Some(&model),
        )
        .await
        {
            eprintln!("{}! {error}{}", paint("38;5;203", ""), reset());
        }
    }

    println!("{}Session saved: {}{}", dim(), session_id, reset());
    Ok(())
}

async fn ask(pool: &SqlitePool, options: &Options, base_url: &str) -> Result<(), String> {
    let prompt = if options.args.first().map(String::as_str) == Some("-") {
        read_stdin().await?
    } else {
        options.args.join(" ")
    };
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err(
            "Nothing to ask. Try `miyori ask \"how are you?\"` or pipe text with `-`.".to_string(),
        );
    }

    let model = resolve_model(base_url, options.requested_model()).await?;
    let agent = resolve_chat_agent(pool, options.agent.as_deref()).await?;

    let session_id = if options.continuous {
        match latest_local_session(pool).await? {
            Some(id) => id,
            None => create_session(pool, prompt).await?,
        }
    } else {
        create_session(pool, prompt).await?
    };

    let reply = run_turn(
        pool,
        &session_id,
        prompt,
        agent.as_ref().map(|agent| agent.0.as_str()),
        Some(&model),
    )
    .await?;

    if io::stdout().is_terminal() {
        println!("{}session {}{}", dim(), short_id(&session_id), reset());
    }
    let _ = reply;
    Ok(())
}

// ── Slash commands inside chat ──────────────────────────────────────────────

enum SlashOutcome {
    Continue,
    Exit,
}

async fn handle_slash_command(
    pool: &SqlitePool,
    raw: &str,
    companion: &mut Option<CliCompanion>,
    model: &mut String,
    base_url: &str,
    session_id: &mut String,
) -> Result<SlashOutcome, String> {
    let mut parts = raw.splitn(2, char::is_whitespace);
    let name = parts.next().unwrap_or("").to_ascii_lowercase();
    let rest = parts.next().unwrap_or("").trim();

    match name.as_str() {
        "exit" | "quit" | "q" => return Ok(SlashOutcome::Exit),
        "help" | "?" => print_chat_help(),
        "new" => {
            let title = companion
                .as_ref()
                .map(|profile| format!("Chat with {}", profile.name))
                .unwrap_or_else(|| "Terminal chat".to_string());
            *session_id = create_session(pool, &title).await?;
            println!(
                "{}New session {}`{}`{}",
                dim(),
                reset(),
                short_id(session_id),
                dim()
            );
        }
        "session" => println!("{}session {}{}", dim(), session_id, reset()),
        "history" => print_history(pool, session_id, 10).await?,
        "companions" => list_companions_ui(pool).await?,
        "companion" => {
            if rest.is_empty() {
                println!(
                    "{}This chat is talking to {}. Use /companions to list all.{}",
                    dim(),
                    display_name(companion.as_ref()),
                    reset()
                );
            } else {
                let profile = find_companion(pool, rest).await?;
                println!(
                    "{}This chat now talks to {}. The app's active companion is unchanged.{}",
                    dim(),
                    profile.name,
                    reset()
                );
                *companion = Some(profile);
            }
        }
        "model" => {
            if rest.is_empty() {
                println!("{}model {}{}", dim(), model, reset());
            } else {
                let available = probe_models(base_url).await?;
                if !available.iter().any(|candidate| candidate == rest) {
                    println!(
                        "{}`{}` is not installed. Installed: {}{}",
                        dim(),
                        rest,
                        available.join(", "),
                        reset()
                    );
                } else {
                    *model = rest.to_string();
                    println!("{}model {}{}", dim(), model, reset());
                }
            }
        }
        "status" => print_status_line(pool, companion.as_ref(), model, base_url).await?,
        other => println!("{}Unknown command /{other}. Try /help.{}", dim(), reset()),
    }
    Ok(SlashOutcome::Continue)
}

// ── Other commands ──────────────────────────────────────────────────────────

async fn companion_command(pool: &SqlitePool, options: &Options) -> Result<(), String> {
    match options.args.first().map(String::as_str) {
        None | Some("list") => list_companions_ui(pool).await,
        Some("show") => {
            let profile = active_companion(pool)
                .await?
                .ok_or_else(|| "No companion is active yet.".to_string())?;
            if options.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "id": profile.id,
                        "name": profile.name,
                        "tagline": profile.tagline,
                        "description": profile.description,
                        "personality": profile.personality,
                        "tags": profile.tags,
                        "avatarPath": profile.avatar_path,
                        "voiceId": profile.voice_id,
                        "active": true,
                    }))
                    .unwrap_or_default()
                );
            } else {
                print_companion_detail(&profile, true);
            }
            Ok(())
        }
        Some("use") => {
            let needle = options.args[1..].join(" ");
            let profile = find_companion(pool, &needle).await?;
            db::set_setting(pool, ACTIVE_COMPANION_PROFILE_KEY, &profile.id).await?;
            println!(
                "{}Active companion is now {}.{}",
                paint("38;5;150", ""),
                profile.name,
                reset()
            );
            Ok(())
        }
        Some("create") => {
            let mut name_parts: Vec<String> = Vec::new();
            let mut tagline = String::new();
            let mut personality = String::new();
            let mut iter = options.args[1..].iter();
            while let Some(arg) = iter.next() {
                match arg.as_str() {
                    "--tagline" => tagline = iter.next().cloned().unwrap_or_default(),
                    "--personality" => personality = iter.next().cloned().unwrap_or_default(),
                    other => name_parts.push(other.to_string()),
                }
            }
            let name = name_parts.join(" ");
            let name = name.trim();
            if name.is_empty() {
                return Err(
                    "Give the companion a name: `miyori-cli companion create Hana`.".into(),
                );
            }
            let id = db::new_id("companion");
            let now = db::now_ms();
            sqlx::query(
                "INSERT INTO companion_profiles
                     (id, name, tagline, description, personality, tags, avatar_path, voice_id, created_at, updated_at)
                 VALUES (?, ?, ?, '', ?, '', NULL, NULL, ?, ?)",
            )
            .bind(&id)
            .bind(name)
            .bind(tagline)
            .bind(personality)
            .bind(now)
            .bind(now)
            .execute(pool)
            .await
            .map_err(|error| format!("Could not create the companion: {error}"))?;

            let has_active = active_companion(pool).await?.is_some();
            if !has_active {
                db::set_setting(pool, ACTIVE_COMPANION_PROFILE_KEY, &id).await?;
            }
            println!(
                "{}Created {} ({}).{}",
                paint("38;5;150", ""),
                name,
                short_id(&id),
                reset()
            );
            Ok(())
        }
        Some(other) => Err(format!(
            "Unknown companion action `{other}`. Use list, show, use <id|name>, or create <name>."
        )),
    }
}

async fn list_companions_ui(pool: &SqlitePool) -> Result<(), String> {
    let profiles = list_companions(pool).await?;
    if profiles.is_empty() {
        println!(
            "{}No companions yet. Create one in the app or with `miyori-cli companion create <name>`.{}",
            dim(),
            reset()
        );
        return Ok(());
    }
    let active = active_companion(pool).await?.map(|profile| profile.id);
    println!("{}Companions{}", paint("38;5;183", ""), reset());
    for profile in &profiles {
        let marker = if Some(&profile.id) == active.as_ref() {
            paint("38;5;150", "●")
        } else {
            format!("{}○{}", dim(), reset())
        };
        println!(
            "  {} {} {}{}",
            marker,
            short_id(&profile.id),
            paint("38;5;252", &profile.name),
            if profile.tagline.trim().is_empty() {
                String::new()
            } else {
                format!(" — {}", profile.tagline)
            }
        );
    }
    Ok(())
}

fn print_companion_detail(profile: &CliCompanion, active: bool) {
    let suffix = if active {
        format!("{} (active){}", dim(), reset())
    } else {
        String::new()
    };
    println!("{} {}", paint("38;5;183", &profile.name), suffix);
    if !profile.tagline.trim().is_empty() {
        println!("  tagline: {}", profile.tagline);
    }
    if !profile.description.trim().is_empty() {
        println!("  about: {}", profile.description);
    }
    if !profile.personality.trim().is_empty() {
        println!("  personality: {}", profile.personality);
    }
    if !profile.tags.trim().is_empty() {
        println!("  tags: {}", profile.tags);
    }
    if let Some(avatar) = &profile.avatar_path {
        println!("  avatar: {}", avatar);
    }
    if let Some(voice) = &profile.voice_id {
        println!("  voice: {}", voice);
    }
    println!("  id: {}", profile.id);
    let _ = (profile.created_at, profile.updated_at);
}

async fn sessions_command(pool: &SqlitePool, options: &Options) -> Result<(), String> {
    let sessions = db::list_sessions(pool).await?;
    if options.json {
        let payload: Vec<_> = sessions
            .iter()
            .map(|session| {
                serde_json::json!({
                    "id": session.id,
                    "title": session.title,
                    "workspace": session.workspace,
                    "updatedAt": session.updated_at,
                    "error": session.last_error,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_default()
        );
        return Ok(());
    }

    if sessions.is_empty() {
        println!(
            "{}No sessions yet. Start one with `miyori-cli chat`.{}",
            dim(),
            reset()
        );
        return Ok(());
    }
    println!("{}Sessions{}", paint("38;5;183", ""), reset());
    for session in sessions.iter().take(20) {
        println!(
            "  {} {:<9} {}{}",
            short_id(&session.id),
            age(session.updated_at),
            paint("38;5;252", &session.title),
            session
                .last_error
                .as_ref()
                .map(|error| format!("  {}! {error}{}", paint("38;5;203", ""), reset()))
                .unwrap_or_default()
        );
    }
    Ok(())
}

async fn history_command(pool: &SqlitePool, options: &Options) -> Result<(), String> {
    let target = match options.args.first().map(String::as_str) {
        None | Some("last") => latest_local_session(pool).await?.ok_or_else(|| {
            "No terminal session yet. Start one with `miyori-cli chat`.".to_string()
        })?,
        Some("-c") | Some("--continue") => latest_local_session(pool)
            .await?
            .ok_or_else(|| "No terminal session yet.".to_string())?,
        Some(id) => resolve_session(pool, id).await?,
    };
    print_history(pool, &target, 200).await
}

async fn resolve_session(pool: &SqlitePool, needle: &str) -> Result<String, String> {
    if db::get_session(pool, needle).await?.is_some() {
        return Ok(needle.to_string());
    }
    let all = db::list_sessions(pool).await?;
    let matches: Vec<_> = all
        .iter()
        .filter(|session| {
            session.id == needle || session.id.starts_with(needle) || session.id.ends_with(needle)
        })
        .collect();
    match matches.len() {
        0 => Err(format!("No session matches `{needle}`.")),
        1 => Ok(matches[0].id.clone()),
        _ => Err(format!(
            "`{needle}` matches {} sessions. Use more of the id.",
            matches.len()
        )),
    }
}

async fn print_history(pool: &SqlitePool, session_id: &str, limit: usize) -> Result<(), String> {
    let messages = db::list_messages(pool, session_id).await?;
    let start = messages.len().saturating_sub(limit);
    for message in &messages[start..] {
        let (label, color) = if message.role == "assistant" {
            ("miyori", "38;5;183")
        } else {
            ("you", "38;5;252")
        };
        println!("{} {} {}", paint(color, label), dim(), message.content);
    }
    if messages.is_empty() {
        println!("{}No messages yet.{}", dim(), reset());
    }
    Ok(())
}

async fn models_command(
    pool: &SqlitePool,
    options: &Options,
    base_url: &str,
) -> Result<(), String> {
    let runtime = ollama::probe(base_url).await;
    if options.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "available": runtime.available,
                "baseUrl": runtime.base_url,
                "models": runtime.models.iter().map(|model| serde_json::json!({
                    "name": model.name,
                    "size": model.size,
                })).collect::<Vec<_>>(),
                "recommended": runtime.recommended_model,
                "message": runtime.message,
            }))
            .unwrap_or_default()
        );
        return Ok(());
    }

    let _ = pool;
    println!("{}Local models at {}{}", dim(), base_url, reset());
    if !runtime.available {
        println!("  {}", runtime.message);
        return Ok(());
    }
    if runtime.models.is_empty() {
        println!("  No models installed. Try `ollama pull {DEFAULT_MODEL}`.");
        return Ok(());
    }
    for model in &runtime.models {
        let marker = if Some(&model.name) == runtime.recommended_model.as_ref() {
            paint("38;5;150", "●")
        } else {
            dim().to_string() + "○" + reset()
        };
        println!("  {} {:<24} {}", marker, model.name, human_size(model.size));
    }
    Ok(())
}

async fn status_command(
    pool: &SqlitePool,
    options: &Options,
    base_url: &str,
) -> Result<(), String> {
    let data_dir = options.data_dir_or_default();
    let db_path = data_dir.join("miyori.sqlite3");
    let companion = active_companion(pool).await?;
    let sessions = db::list_sessions(pool).await?;
    let profiles = list_companions(pool).await?;
    let runtime = ollama::probe(base_url).await;

    if options.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "dataDir": data_dir,
                "database": db_path,
                "databaseExists": db_path.exists(),
                "companions": profiles.len(),
                "activeCompanion": companion.as_ref().map(|profile| serde_json::json!({
                    "id": profile.id,
                    "name": profile.name,
                })),
                "sessions": sessions.len(),
                "ollama": {
                    "available": runtime.available,
                    "baseUrl": runtime.base_url,
                    "models": runtime.models.len(),
                    "recommended": runtime.recommended_model,
                },
            }))
            .unwrap_or_default()
        );
        return Ok(());
    }

    println!("{}Miyori CLI{}", paint("38;5;183", ""), reset());
    println!("  data dir   {}", data_dir.display());
    println!(
        "  database   {}{}",
        db_path.display(),
        if db_path.exists() {
            ""
        } else {
            " (not created yet)"
        }
    );
    println!(
        "  companion  {}{}",
        display_name(companion.as_ref()),
        companion
            .as_ref()
            .map(|profile| format!(" ({})", short_id(&profile.id)))
            .unwrap_or_default()
    );
    println!("  companions {}", profiles.len());
    println!("  sessions   {}", sessions.len());
    println!(
        "  ollama     {}{}",
        if runtime.available {
            "ready"
        } else {
            "offline"
        },
        runtime
            .recommended_model
            .as_ref()
            .map(|model| format!(" · {model}"))
            .unwrap_or_default()
    );
    if !runtime.available {
        println!("             {}", runtime.message);
    }
    Ok(())
}

async fn print_status_line(
    pool: &SqlitePool,
    companion: Option<&CliCompanion>,
    model: &str,
    base_url: &str,
) -> Result<(), String> {
    let runtime = ollama::probe(base_url).await;
    let sessions = db::list_sessions(pool).await?.len();
    println!(
        "{}companion {} · model {} · ollama {} · {} sessions{}",
        dim(),
        display_name(companion),
        model,
        if runtime.available {
            "ready"
        } else {
            "offline"
        },
        sessions,
        reset()
    );
    Ok(())
}

// ── Agents ──────────────────────────────────────────────────────────────────

async fn resolve_agent(pool: &SqlitePool, needle: &str) -> Result<agents::Agent, String> {
    let needle = needle.trim();
    let all = agents::list(pool).await?;
    if let Some(exact) = all.iter().find(|agent| agent.id == needle) {
        return Ok(exact.clone());
    }
    let matches: Vec<&agents::Agent> = all
        .iter()
        .filter(|agent| agent.name.eq_ignore_ascii_case(needle) || agent.id.starts_with(needle))
        .collect();
    match matches.len() {
        0 => Err(format!("No agent matches `{needle}`.")),
        1 => Ok(matches[0].clone()),
        _ => Err(format!(
            "`{needle}` matches {} agents. Use the id.",
            matches.len()
        )),
    }
}

async fn agents_command(pool: &SqlitePool, options: &Options) -> Result<(), String> {
    match options.args.first().map(String::as_str) {
        None | Some("list") => {
            let all = agents::list(pool).await?;
            if options.json {
                println!("{}", serde_json::to_string_pretty(&all).unwrap_or_default());
                return Ok(());
            }
            if all.is_empty() {
                println!(
                    "{}No agents yet. Create one with `miyori agents create <name>`.{}",
                    dim(),
                    reset()
                );
                return Ok(());
            }
            println!("{}Agents{}", paint("38;5;183", ""), reset());
            for agent in all {
                println!(
                    "  {} {}{}",
                    short_id(&agent.id),
                    paint("38;5;252", &agent.name),
                    if agent.description.trim().is_empty() {
                        String::new()
                    } else {
                        format!(" — {}", agent.description)
                    }
                );
            }
            Ok(())
        }
        Some("create") => {
            let mut name_parts = Vec::new();
            let mut description = String::new();
            let mut system_prompt = String::new();
            let mut model = None;
            let mut iter = options.args[1..].iter();
            while let Some(arg) = iter.next() {
                match arg.as_str() {
                    "--description" => description = iter.next().cloned().unwrap_or_default(),
                    "--prompt" => system_prompt = iter.next().cloned().unwrap_or_default(),
                    "--model" => model = iter.next().cloned(),
                    other => name_parts.push(other.to_string()),
                }
            }
            let name = name_parts.join(" ");
            let agent = agents::create(
                pool,
                &agents::AgentInput {
                    name,
                    description,
                    system_prompt,
                    model,
                    provider: None,
                    skills: String::new(),
                },
            )
            .await?;
            println!(
                "{}Created agent {} ({}).{}",
                paint("38;5;150", ""),
                agent.name,
                short_id(&agent.id),
                reset()
            );
            Ok(())
        }
        Some("show") => {
            let needle = options.args[1..].join(" ");
            let agent = resolve_agent(pool, &needle).await?;
            if options.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&agent).unwrap_or_default()
                );
            } else {
                println!("{} {}", paint("38;5;183", &agent.name), dim());
                println!("  id: {}", agent.id);
                if !agent.description.is_empty() {
                    println!("  description: {}", agent.description);
                }
                if !agent.system_prompt.is_empty() {
                    println!("  instructions: {}", agent.system_prompt);
                }
                if let Some(model) = agent.model {
                    println!("  model: {model}");
                }
                if !agent.skills.is_empty() {
                    println!("  skills: {}", agent.skills);
                }
            }
            Ok(())
        }
        Some("delete") => {
            let needle = options.args[1..].join(" ");
            let agent = resolve_agent(pool, &needle).await?;
            agents::delete(pool, &agent.id).await?;
            println!("{}Deleted {}.{}", dim(), agent.name, reset());
            Ok(())
        }
        Some(other) => Err(format!(
            "Unknown agents action `{other}`. Use list, create, show or delete."
        )),
    }
}

// ── Skills ──────────────────────────────────────────────────────────────────

async fn skills_command(pool: &SqlitePool, options: &Options) -> Result<(), String> {
    match options.args.first().map(String::as_str) {
        None | Some("list") => {
            let all = skills::list(pool).await?;
            if options.json {
                println!("{}", serde_json::to_string_pretty(&all).unwrap_or_default());
                return Ok(());
            }
            println!("{}Skills{}", paint("38;5;183", ""), reset());
            for skill in all {
                println!(
                    "  {} {:<18} {}",
                    if skill.enabled {
                        paint("38;5;150", "●")
                    } else {
                        format!("{}○{}", dim(), reset())
                    },
                    skill.id,
                    skill.description
                );
            }
            Ok(())
        }
        Some("enable") | Some("disable") => {
            let enable = options.args[0] == "enable";
            let id = options
                .args
                .get(1)
                .ok_or_else(|| "Give a skill id.".to_string())?;
            let skill = skills::set_enabled(pool, id, enable).await?;
            println!(
                "{} {} is now {}.",
                paint("38;5;150", "✓"),
                skill.name,
                if enable { "enabled" } else { "disabled" }
            );
            Ok(())
        }
        Some("install") => {
            let id = options
                .args
                .get(1)
                .ok_or_else(|| "Give a built-in skill id.".to_string())?;
            let skill = skills::install(pool, id).await?;
            println!(
                "{}Installed {}.{}",
                paint("38;5;150", ""),
                skill.name,
                reset()
            );
            Ok(())
        }
        Some(other) => Err(format!(
            "Unknown skills action `{other}`. Use list, enable, disable or install."
        )),
    }
}

// ── Memory ─────────────────────────────────────────────────────────────────

async fn memory_command(pool: &SqlitePool, options: &Options) -> Result<(), String> {
    match options.args.first().map(String::as_str) {
        None | Some("list") => {
            let scope = options.args.get(1).map(String::as_str);
            let entries = memory::list(pool, scope).await?;
            if options.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&entries).unwrap_or_default()
                );
                return Ok(());
            }
            if entries.is_empty() {
                println!(
                    "{}No memory yet. Add one with `miyori memory add \"...\"`.{}",
                    dim(),
                    reset()
                );
                return Ok(());
            }
            println!("{}Memory{}", paint("38;5;183", ""), reset());
            for entry in entries {
                println!(
                    "  {} [{}] {}",
                    short_id(&entry.id),
                    entry.scope,
                    entry.content
                );
            }
            Ok(())
        }
        Some("add") => {
            let mut scope = memory::GLOBAL_SCOPE.to_string();
            let mut content_parts = Vec::new();
            let mut iter = options.args[1..].iter();
            while let Some(arg) = iter.next() {
                match arg.as_str() {
                    "--scope" => scope = iter.next().cloned().unwrap_or_default(),
                    other => content_parts.push(other.to_string()),
                }
            }
            let entry = memory::create(
                pool,
                &memory::MemoryInput {
                    scope,
                    content: content_parts.join(" "),
                    source: "cli".to_string(),
                },
            )
            .await?;
            println!(
                "{}Saved memory {}.{}",
                paint("38;5;150", ""),
                short_id(&entry.id),
                reset()
            );
            Ok(())
        }
        Some("delete") => {
            let needle = options
                .args
                .get(1)
                .ok_or_else(|| "Give a memory id.".to_string())?;
            let entries = memory::list(pool, None).await?;
            let matches: Vec<_> = entries
                .iter()
                .filter(|entry| entry.id.starts_with(needle))
                .collect();
            if matches.len() != 1 {
                return Err(format!(
                    "`{needle}` matches {} memories. Use more of the id.",
                    matches.len()
                ));
            }
            memory::delete(pool, &matches[0].id).await?;
            println!("{}Deleted memory.{}", dim(), reset());
            Ok(())
        }
        Some(other) => Err(format!(
            "Unknown memory action `{other}`. Use list, add or delete."
        )),
    }
}

// ── Configuration and credentials ──────────────────────────────────────────

async fn config_command(pool: &SqlitePool, options: &Options) -> Result<(), String> {
    match options.args.first().map(String::as_str) {
        None | Some("show") => {
            let settings = db::list_settings(pool).await?;
            if options.json {
                let redacted: Vec<serde_json::Value> = settings
                    .iter()
                    .map(|row| {
                        serde_json::json!({
                            "key": row.key,
                            "value": if config::is_secret_like_setting_key(&row.key) {
                                serde_json::Value::Null
                            } else {
                                serde_json::Value::String(row.value.clone())
                            },
                            "updated_at": row.updated_at,
                        })
                    })
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&redacted).unwrap_or_default()
                );
                return Ok(());
            }
            println!("{}Miyori configuration{}", paint("38;5;183", ""), reset());
            println!("  data dir   {}", config::data_dir().display());
            println!("  database   {}", config::database_path().display());
            println!("  server     {}", config::server_url());
            println!("  ollama     {}", ollama::base_url());
            for setting in settings {
                if config::is_secret_like_setting_key(&setting.key) {
                    println!(
                        "  {:<24} [redacted — use miyori auth for credentials]",
                        setting.key
                    );
                } else {
                    println!("  {:<24} {}", setting.key, setting.value);
                }
            }
            Ok(())
        }
        Some("get") => {
            let key = options
                .args
                .get(1)
                .ok_or_else(|| "Give a setting key.".to_string())?;
            if config::is_secret_like_setting_key(key) {
                return Err(
                    "Refusing to print a secret-like setting. Manage credentials with `miyori auth`."
                        .to_string(),
                );
            }
            match db::get_setting(pool, key).await? {
                Some(value) => println!("{value}"),
                None => return Err(format!("No setting named `{key}`.")),
            }
            Ok(())
        }
        Some("set") => {
            let key = options
                .args
                .get(1)
                .ok_or_else(|| "Give a setting key.".to_string())?;
            if config::is_secret_like_setting_key(key) {
                return Err(
                    "Refusing to store a secret in plain settings. Use `miyori auth set <provider>` instead."
                        .to_string(),
                );
            }
            let value = options.args[2..].join(" ");
            db::set_setting(pool, key, &value).await?;
            println!("{}Saved {}.{}", paint("38;5;150", ""), key, reset());
            Ok(())
        }
        Some(other) => Err(format!(
            "Unknown config action `{other}`. Use show, get or set."
        )),
    }
}

const KNOWN_SECRET_ACCOUNTS: &[(&str, &str)] = &[
    ("openrouter", providers::OPENROUTER_KEY_ACCOUNT),
    ("elevenlabs", "miyori.elevenlabs.api-key"),
    ("riggle", "miyori.riggle.api-key"),
    ("remote", "miyori.remote.secret"),
];

async fn auth_command(options: &Options) -> Result<(), String> {
    let path = options.data_dir_or_default().join("secrets.json");
    match options.args.first().map(String::as_str) {
        None | Some("status") => {
            println!("{}Credentials{}", paint("38;5;183", ""), reset());
            for (label, account) in KNOWN_SECRET_ACCOUNTS {
                let has = secrets::has_at(&path, account);
                println!(
                    "  {} {:<12} {}",
                    if has {
                        paint("38;5;150", "●")
                    } else {
                        format!("{}○{}", dim(), reset())
                    },
                    label,
                    if has { "configured" } else { "not set" }
                );
            }
            println!(
                "{}Secrets live in {} with private permissions, never in SQLite.{}",
                dim(),
                path.display(),
                reset()
            );
            Ok(())
        }
        Some("set") => {
            let label = options
                .args
                .get(1)
                .ok_or_else(|| "Give a credential name, e.g. `openrouter`.".to_string())?;
            let account = KNOWN_SECRET_ACCOUNTS
                .iter()
                .find(|(name, _)| name == label)
                .map(|(_, account)| *account)
                .unwrap_or(label.as_str());
            let value = if let Some(value) = options.args.get(2) {
                value.clone()
            } else {
                read_stdin().await?
            };
            secrets::set_at(&path, account, value.trim())?;
            println!(
                "{}Saved the {} credential.{}",
                paint("38;5;150", ""),
                label,
                reset()
            );
            Ok(())
        }
        Some("delete") => {
            let label = options
                .args
                .get(1)
                .ok_or_else(|| "Give a credential name.".to_string())?;
            let account = KNOWN_SECRET_ACCOUNTS
                .iter()
                .find(|(name, _)| name == label)
                .map(|(_, account)| *account)
                .unwrap_or(label.as_str());
            secrets::delete_at(&path, account)?;
            println!("{}Deleted the {} credential.{}", dim(), label, reset());
            Ok(())
        }
        Some(other) => Err(format!(
            "Unknown auth action `{other}`. Use status, set or delete."
        )),
    }
}

async fn export_command(pool: &SqlitePool, options: &Options) -> Result<(), String> {
    let snapshot = export::snapshot(pool).await?;
    let text = serde_json::to_string_pretty(&snapshot)
        .map_err(|error| format!("Could not serialize the export: {error}"))?;
    match options.args.first() {
        Some(path) => {
            if let Some(parent) = std::path::Path::new(path).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|error| {
                    format!(
                        "Could not create the export folder {}: {error}",
                        parent.display()
                    )
                })?;
            }
            std::fs::write(path, text)
                .map_err(|error| format!("Could not write the export to {path}: {error}"))?;
            println!(
                "{}Exported companions, agents, memory, settings and conversations to {}.{}",
                paint("38;5;150", ""),
                path,
                reset()
            );
            println!(
                "{}API keys are not included. Back them up separately if you need them.{}",
                dim(),
                reset()
            );
            Ok(())
        }
        None => {
            println!("{text}");
            Ok(())
        }
    }
}

// ── Diagnostics ────────────────────────────────────────────────────────────

fn check(label: &str, ok: bool, detail: &str) {
    let marker = if ok {
        paint("38;5;150", "✓")
    } else {
        paint("38;5;203", "✗")
    };
    println!("  {marker} {label:<18} {detail}");
}

fn note(label: &str, detail: &str) {
    println!("  {} {label:<18} {detail}", paint("38;5;183", "○"));
}

async fn doctor_command(
    pool: &SqlitePool,
    options: &Options,
    base_url: &str,
) -> Result<(), String> {
    println!("{}Miyori doctor{}", paint("38;5;183", ""), reset());
    let data_dir = options.data_dir_or_default();
    let database = data_dir.join("miyori.sqlite3");
    check(
        "data directory",
        data_dir.is_dir(),
        &data_dir.display().to_string(),
    );
    check(
        "database",
        database.is_file(),
        &database.display().to_string(),
    );

    let sessions = db::list_sessions(pool).await?.len();
    let profiles = crate::companions::list(pool).await?.len();
    check(
        "local data",
        true,
        &format!("{sessions} sessions · {profiles} companions"),
    );

    let runtime = ollama::probe(base_url).await;
    let runtime_detail = if runtime.available {
        format!("{base_url} · {} models", runtime.models.len())
    } else {
        runtime.message.clone()
    };
    check("ollama", runtime.available, &runtime_detail);

    let dist = config::web_dist_dir().join("index.html");
    check("browser build", dist.is_file(), &dist.display().to_string());

    let port_free = tokio::net::TcpListener::bind(("127.0.0.1", config::server_port()))
        .await
        .is_ok();
    check(
        "server port",
        port_free,
        &format!(
            "127.0.0.1:{} {}",
            config::server_port(),
            if port_free {
                "available"
            } else {
                "already in use (Miyori may be running)"
            }
        ),
    );

    let connections = providers::list_connections(pool).await?.len();
    check(
        "providers",
        true,
        &format!("{connections} connections configured"),
    );
    let secrets_path = data_dir.join("secrets.json");
    if secrets::has_at(&secrets_path, providers::OPENROUTER_KEY_ACCOUNT) {
        check("openrouter key", true, "configured");
    } else {
        note("openrouter key", "optional · not set");
    }

    let git = std::process::Command::new("git")
        .args(["remote", "get-url", "origin"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string());
    check(
        "git remote",
        git.is_some(),
        git.as_deref().unwrap_or("not a git checkout"),
    );

    println!(
        "\n{}Fix anything marked ✗ before reporting a bug.{}",
        dim(),
        reset()
    );
    Ok(())
}

async fn update_command() -> Result<(), String> {
    println!(
        "{}Current version: {}{}",
        dim(),
        env!("CARGO_PKG_VERSION"),
        reset()
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|error| format!("Could not prepare the update check: {error}"))?;
    let response = client
        .get("https://api.github.com/repos/ghostfacethegreat/miyori-ai/releases/latest")
        .header("User-Agent", "miyori-cli")
        .send()
        .await
        .map_err(|error| format!("Could not reach GitHub: {error}"))?;

    if !response.status().is_success() {
        println!(
            "{}No published release is available yet (HTTP {}). Reinstall or rebuild from source.{}\n{}  https://github.com/ghostfacethegreat/miyori-ai{}",
            dim(),
            response.status(),
            reset(),
            dim(),
            reset()
        );
        return Ok(());
    }
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|error| format!("GitHub returned an unreadable response: {error}"))?;
    let tag = body["tag_name"].as_str().unwrap_or("unknown");
    let url = body["html_url"]
        .as_str()
        .unwrap_or("https://github.com/ghostfacethegreat/miyori-ai/releases");
    if tag.trim_start_matches('v') == env!("CARGO_PKG_VERSION") {
        println!(
            "{}Miyori is up to date ({}).{}",
            paint("38;5;150", ""),
            tag,
            reset()
        );
    } else {
        println!(
            "{}A newer release is available: {}{}",
            paint("38;5;150", ""),
            tag,
            reset()
        );
        println!("  {url}");
        println!(
            "{}Binary replacement is left to the installer so a running CLI never overwrites itself.{}",
            dim(),
            reset()
        );
    }
    Ok(())
}

// ── Model resolution ────────────────────────────────────────────────────────

async fn probe_models(base_url: &str) -> Result<Vec<String>, String> {
    let runtime = ollama::probe(base_url).await;
    if !runtime.available {
        return Err(format!(
            "No local model server at {base_url}. Start Ollama with `ollama serve`."
        ));
    }
    Ok(runtime.models.into_iter().map(|model| model.name).collect())
}

async fn resolve_model(base_url: &str, requested: Option<String>) -> Result<String, String> {
    let runtime = ollama::probe(base_url).await;
    if !runtime.available {
        return Err(format!(
            "Miyori's CLI talks to a local Ollama server, and none is reachable at {base_url}.\n\
             Start it with `ollama serve`, then install a model with `ollama pull {DEFAULT_MODEL}`.\n\
             Set MIYORI_OLLAMA_URL to use a different address."
        ));
    }

    if let Some(model) = requested {
        if runtime
            .models
            .iter()
            .any(|candidate| candidate.name == model)
        {
            return Ok(model);
        }
        let installed: Vec<&str> = runtime
            .models
            .iter()
            .map(|candidate| candidate.name.as_str())
            .collect();
        if installed.is_empty() {
            return Err(format!(
                "`{model}` is not installed and no models are available. Run `ollama pull {model}`."
            ));
        }
        eprintln!(
            "{}`{model}` is not installed; using an installed model instead.{}",
            dim(),
            reset()
        );
    }

    runtime
        .recommended_model
        .or_else(|| runtime.models.first().map(|model| model.name.clone()))
        .ok_or_else(|| format!("No local models are installed. Run `ollama pull {DEFAULT_MODEL}`."))
}

// ── Terminal helpers ────────────────────────────────────────────────────────

fn colors_enabled() -> bool {
    io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

fn paint(code: &str, text: &str) -> String {
    if colors_enabled() {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn dim() -> &'static str {
    if colors_enabled() { "\x1b[2m" } else { "" }
}

fn reset() -> &'static str {
    if colors_enabled() { "\x1b[0m" } else { "" }
}

fn display_name(profile: Option<&CliCompanion>) -> String {
    profile
        .map(|profile| profile.name.clone())
        .unwrap_or_else(|| "Miyori".to_string())
}

fn short_id(id: &str) -> String {
    if id.chars().count() <= 20 {
        return id.to_string();
    }
    // `new_id` produces `prefix-<millis>-<sequence>`; the last two segments are
    // stable and unique enough to copy out of a list.
    let parts: Vec<&str> = id.split('-').collect();
    if parts.len() >= 3 {
        let joined = format!("{}-{}", parts[parts.len() - 2], parts[parts.len() - 1]);
        if joined.chars().count() <= 24 {
            return joined;
        }
    }
    let mut tail: Vec<char> = id.chars().rev().take(8).collect();
    tail.reverse();
    tail.into_iter().collect()
}

fn clip_title(text: &str) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim();
    if clean.chars().count() <= TITLE_LIMIT {
        return if clean.is_empty() {
            "Terminal chat".to_string()
        } else {
            clean.to_string()
        };
    }
    let mut clipped: String = clean.chars().take(TITLE_LIMIT).collect();
    if let Some(index) = clipped.rfind(' ')
        && index > TITLE_LIMIT / 2
    {
        clipped.truncate(index);
    }
    format!("{}…", clipped.trim_end())
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn age(timestamp_ms: i64) -> String {
    let seconds = ((db::now_ms() - timestamp_ms).max(0) / 1000) as u64;
    match seconds {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{}m ago", seconds / 60),
        3600..=86_399 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86_400),
    }
}

async fn read_line() -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(|| {
        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(line)),
            Err(error) => Err(format!("Could not read the keyboard input: {error}")),
        }
    })
    .await
    .map_err(|error| format!("Input task failed: {error}"))?
}

async fn read_stdin() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        let mut buffer = String::new();
        io::stdin()
            .read_to_string(&mut buffer)
            .map(|_| buffer)
            .map_err(|error| format!("Could not read standard input: {error}"))
    })
    .await
    .map_err(|error| format!("Input task failed: {error}"))?
}

fn print_banner(companion: Option<&CliCompanion>, model: &str, base_url: &str, session_id: &str) {
    println!();
    println!("{}  ✦ miyori{}", paint("38;5;183", ""), reset());
    println!(
        "{}  {} · {} · {}{}",
        dim(),
        display_name(companion),
        model,
        base_url,
        reset()
    );
    println!(
        "{}  session {} · /help for commands · /exit to leave{}",
        dim(),
        short_id(session_id),
        reset()
    );
    println!();
}

fn print_chat_help() {
    println!(
        "{}\
  /help              show this list\n\
  /exit, /quit       leave the chat\n\
  /new               start a fresh session\n\
  /session           print the current session id\n\
  /history           show the last 10 messages\n\
  /companions        list companions and the active one\n\
  /companion <name>  switch who this chat talks to\n\
  /model [name]      show or switch the local model\n\
  /status            companion, model, server and session summary{}",
        dim(),
        reset()
    );
}

fn print_help() {
    println!(
        "\
{paint}miyori{reset} {version} — Your companion. Your agents. Your world.

{paint}USAGE{reset}
  miyori [OPTIONS] [COMMAND]

{paint}COMMANDS{reset}
  start                   Start the browser app and open it
  serve                   Start the browser app server without opening a browser
  chat                    Talk to the active companion (default)
  ask <text | ->          One-shot turn; `-` reads the prompt from stdin
  companion [list]        List companions
  companion show          Show the active companion
  companion use <id|name> Make a companion active everywhere
  companion create <name> [--tagline <text>] [--personality <text>]
  agents [list]           List agents
  agents create <name> [--description <text>] [--prompt <text>] [--model <id>]
  agents show <id|name>   Inspect an agent
  agents delete <id|name> Remove an agent
  skills [list]           List installed skills and their state
  skills enable <id>      Enable a skill
  skills disable <id>     Disable a skill
  skills install <id>     Install a built-in skill
  memory [list] [scope]   List saved memory
  memory add <text> [--scope <scope>]
  memory delete <id>      Delete a memory entry
  config [show]           Show Miyori settings
  config get <key>        Read one setting
  config set <key> <value> Save one setting
  auth [status]           Show which provider credentials exist
  auth set <name> [value]  Save a credential (reads stdin when value is omitted)
  auth delete <name>      Remove a credential
  export [file]           Export your data as JSON (secrets excluded)
  sessions                List saved sessions (shared with the browser app)
  history [id|last]       Print a transcript
  models                  List local Ollama models
  status                  Database, companion and model status
  doctor                  Check the install, database, model and server
  update                  Check for a newer published release
  version                 Print the version
  help                    This message

{paint}CHAT COMMANDS{reset}
  /help /exit /new /session /history /companions /companion /model /status

{paint}OPTIONS{reset}
  --data-dir <path>       Override Miyori's data directory
  --model, -m <name>      Use a specific local model
  --base-url <url>        Ollama address (default http://127.0.0.1:11434)
  --agent <id|name>       Chat with this agent (chat/ask)
  --host <host>           With `serve`, the bind address (default 127.0.0.1)
  --port <port>           With `serve`, the bind port (default 8787)
  --continue, -c          With `ask`, continue the latest terminal session
  --json                  Machine-readable output where supported
  -h, --help              Show this help
  -V, --version           Show the version

{paint}ENVIRONMENT{reset}
  MIYORI_DATA_DIR         Override the data directory
  MIYORI_OLLAMA_URL       Override the Ollama address
  MIYORI_MODEL            Default local model
  MIYORI_HOST / MIYORI_PORT   Browser server bind address
  MIYORI_SERVER_TOKEN     Required when binding beyond loopback
  MIYORI_OPENROUTER_API_KEY   Provider key without the secrets file
  NO_COLOR                Disable colour

{paint}EXAMPLES{reset}
  miyori start
  miyori ask \"what should I work on today?\"
  echo \"summarize my progress\" | miyori ask -
  miyori companion use Hana
  miyori agents create Reviewer --prompt \"Review for security bugs\"
  miyori chat --agent Reviewer
  miyori serve --host 127.0.0.1 --port 8787",
        version = env!("CARGO_PKG_VERSION"),
        paint = paint("38;5;183", ""),
        reset = reset()
    );
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_global_options_and_a_command() {
        let options = Options::parse(
            ["--model", "phi3:mini", "--json", "ask", "hello"]
                .map(str::to_string)
                .into_iter(),
        )
        .expect("valid arguments");

        assert_eq!(options.command, "ask");
        assert_eq!(options.args, vec!["hello".to_string()]);
        assert_eq!(options.model.as_deref(), Some("phi3:mini"));
        assert!(options.json);
    }

    #[test]
    fn rejects_unknown_flags() {
        let error = Options::parse(["--nope"].map(str::to_string).into_iter())
            .expect_err("unknown flags are rejected");
        assert!(error.contains("--nope"));
    }

    #[test]
    fn subcommand_flags_are_passed_through() {
        let options = Options::parse(
            ["agents", "create", "Reviewer", "--prompt", "Be exact"]
                .map(str::to_string)
                .into_iter(),
        )
        .expect("subcommand flags are not global typos");
        assert_eq!(options.command, "agents");
        assert_eq!(
            options.args,
            vec!["create", "Reviewer", "--prompt", "Be exact"]
        );
    }

    #[test]
    fn missing_flag_values_are_errors() {
        let error = Options::parse(["--data-dir"].map(str::to_string).into_iter())
            .expect_err("missing value is rejected");
        assert!(error.contains("--data-dir"));
    }

    #[test]
    fn titles_are_clipped_on_word_boundaries() {
        let title = clip_title(
            "This is a deliberately long first message that should not become the whole session title",
        );
        assert!(title.chars().count() <= TITLE_LIMIT + 1);
        assert!(title.ends_with('…'));
        assert!(!title.contains("  "));
    }

    #[test]
    fn empty_titles_fall_back() {
        assert_eq!(clip_title("   "), "Terminal chat");
    }

    #[test]
    fn parses_agent_and_server_flags() {
        let options = Options::parse(
            ["--agent", "Reviewer", "chat"]
                .map(str::to_string)
                .into_iter(),
        )
        .expect("valid arguments");
        assert_eq!(options.agent.as_deref(), Some("Reviewer"));
        assert_eq!(options.command, "chat");

        let options = Options::parse(
            ["--host", "0.0.0.0", "--port", "9999", "serve"]
                .map(str::to_string)
                .into_iter(),
        )
        .expect("valid arguments");
        assert_eq!(options.host.as_deref(), Some("0.0.0.0"));
        assert_eq!(options.port, Some(9999));
        assert_eq!(options.command, "serve");

        assert!(
            Options::parse(["--port", "nope", "serve"].map(str::to_string).into_iter()).is_err()
        );
    }

    #[test]
    fn human_sizes_are_readable() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2.0 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn short_ids_use_the_trailing_segment_only_when_long() {
        assert_eq!(short_id("companion-sample-001"), "companion-sample-001");
        assert_eq!(
            short_id("session-1765000000-00000001"),
            "1765000000-00000001"
        );
        assert_eq!(short_id("abc-1234"), "abc-1234");
    }
}

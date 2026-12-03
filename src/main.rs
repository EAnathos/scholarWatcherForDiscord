//! ScholarWatcher: Discord bot for automated bibliographic monitoring.
//!
//! ```text
//! scholarwatcher                          run the bot
//! scholarwatcher register [--guild=ID]    register slash commands
//! ```

mod bot;
mod config;
mod crypto;
mod db;
mod http;
mod i18n;
mod sources;
mod watch;

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use poise::serenity_prelude::GuildId;
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::crypto::Crypto;
use crate::db::Db;
use crate::sources::{AntCat, SerpApi, Sources};
use crate::watch::{Runner, Scheduler};

enum Command {
    Run,
    Register { guild: Option<GuildId> },
}

fn parse_args() -> Result<Command> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => Ok(Command::Run),
        Some("register") => {
            let guild = match args.get(1).map(String::as_str) {
                None => None,
                Some(arg) => {
                    let id = arg.strip_prefix("--guild=").context("usage: scholarwatcher register [--guild=ID]")?;
                    Some(id.parse().context("invalid guild ID")?)
                }
            };
            Ok(Command::Register { guild })
        }
        Some(other) => bail!("unknown command {other:?} (expected nothing or `register`)"),
    }
}

fn init_logging(config: &Config) {
    // Our crates at LOG_LEVEL, dependencies only from `warn` up.
    let filter = EnvFilter::new(format!("warn,scholarwatcher={}", config.log_level.as_str()));
    tracing_subscriber::fmt().json().with_env_filter(filter).with_current_span(false).init();
}

#[tokio::main]
async fn main() -> Result<()> {
    let command = parse_args()?;
    let config = Config::from_env()?;
    init_logging(&config);

    match command {
        Command::Register { guild } => bot::register_commands(&config, guild).await,
        Command::Run => run(config).await,
    }
}

async fn run(config: Config) -> Result<()> {
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "Starting ScholarWatcher");

    let db = Db::connect(&config.database_url).await.context("database connection failed")?;
    tracing::info!("Database connected and migrated");

    let crypto = Crypto::new(&config.encryption_key);
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("ScholarWatcher/", env!("CARGO_PKG_VERSION")))
        .build()?;

    let mut client = bot::client(&config, {
        let (db, crypto) = (db.clone(), crypto.clone());
        move |discord| {
            let sources =
                Sources { serpapi: SerpApi::new(http.clone(), crypto.clone()), antcat: AntCat::new(http, db.clone()) };
            let runner = Arc::new(Runner::new(db.clone(), sources, discord));
            bot::Data { db, crypto, scheduler: Arc::new(Scheduler::new(runner)) }
        }
    })
    .await?;

    let shard_manager = Arc::clone(&client.shard_manager);
    tokio::spawn(async move {
        shutdown_signal().await;
        tracing::info!("Shutting down");
        shard_manager.shutdown_all().await;
    });

    client.start().await?;
    db.close().await;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM handler");
        tokio::select! {
            _ = ctrl_c => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = ctrl_c.await;
}

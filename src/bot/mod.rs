//! Discord layer: poise framework, slash commands, components and events.

mod commands;
mod components;
pub mod custom_id;
pub mod embeds;
mod events;

use std::sync::Arc;

use anyhow::Result;
use poise::serenity_prelude::{self as serenity, GatewayIntents};
use poise::{CreateReply, FrameworkError};

use crate::config::Config;
use crate::crypto::Crypto;
use crate::db::{Db, Guild, WatchChannel};
use crate::i18n::{DEFAULT_LANG, t, tr};
use crate::sources::SerpApi;
use crate::watch::Scheduler;

pub type Error = anyhow::Error;
pub type Context<'a> = poise::Context<'a, Data, Error>;

/// State shared by every command and event handler.
pub struct Data {
    pub db: Db,
    pub crypto: Crypto,
    pub scheduler: Arc<Scheduler>,
}

impl Data {
    pub fn serpapi(&self) -> &SerpApi {
        &self.scheduler.runner().sources().serpapi
    }
}

/// Builds the Discord client. `make_data` runs once, on the first `Ready`,
/// with the authenticated HTTP client.
pub async fn client<F>(config: &Config, make_data: F) -> Result<serenity::Client>
where
    F: FnOnce(Arc<serenity::Http>) -> Data + Send + Sync + 'static,
{
    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: commands::all(),
            on_error: |error| Box::pin(on_error(error)),
            pre_command: |ctx| {
                Box::pin(async move {
                    tracing::debug!(
                        command = %ctx.command().qualified_name,
                        guild_id = ?ctx.guild_id(),
                        user_id = %ctx.author().id,
                        "Command invoked"
                    );
                })
            },
            event_handler: |framework, event| Box::pin(events::handle(framework, event)),
            ..Default::default()
        })
        .setup(|ctx, ready, _framework| {
            Box::pin(async move {
                tracing::info!(user = %ready.user.tag(), "Bot ready");
                let data = make_data(Arc::clone(&ctx.http));
                data.scheduler.schedule_all(&data.db).await?;
                Ok(data)
            })
        })
        .build();

    Ok(serenity::ClientBuilder::new(&config.discord_token, GatewayIntents::GUILDS).framework(framework).await?)
}

/// Registers slash commands globally, or on a single guild (instant, for development).
pub async fn register_commands(config: &Config, guild: Option<serenity::GuildId>) -> Result<()> {
    let http = serenity::Http::new(&config.discord_token);
    http.set_application_id(config.discord_app_id.into());
    let commands = poise::builtins::create_application_commands(&commands::all());

    match guild {
        Some(guild_id) => {
            guild_id.set_commands(&http, commands).await?;
            tracing::info!(%guild_id, "Commands registered on guild");
        }
        None => {
            serenity::Command::set_global_commands(&http, commands).await?;
            tracing::info!("Commands registered globally");
        }
    }
    Ok(())
}

/// Guild configuration of the current interaction, created on first use.
async fn current_guild(ctx: Context<'_>) -> Result<Guild> {
    let guild_id = ctx.guild_id().ok_or_else(|| anyhow::anyhow!("command used outside a guild"))?;
    ctx.data().db.get_or_create_guild(&guild_id.to_string()).await
}

/// Watch channel targeted by a command: the `channel` option, or else the
/// current channel. Replies with an error and returns `None` if it is not watched.
async fn target_watch_channel(
    ctx: Context<'_>,
    guild: &Guild,
    channel: Option<serenity::GuildChannel>,
) -> Result<Option<WatchChannel>> {
    let channel_id = channel.map_or(ctx.channel_id(), |c| c.id).to_string();
    let watch_channel = ctx.data().db.get_watch_channel(&guild.id, &channel_id).await?;
    if watch_channel.is_none() {
        let mention = format!("<#{channel_id}>");
        reply(ctx, tr(&guild.language, "errors.not_a_watch_channel", &[("channel", &mention)])).await?;
    }
    Ok(watch_channel)
}

async fn reply(ctx: Context<'_>, content: impl Into<String>) -> Result<()> {
    ctx.send(CreateReply::default().content(content).ephemeral(true)).await?;
    Ok(())
}

async fn guild_lang(data: &Data, guild_id: Option<serenity::GuildId>) -> String {
    let Some(guild_id) = guild_id else { return DEFAULT_LANG.to_owned() };
    match data.db.get_guild(&guild_id.to_string()).await {
        Ok(Some(guild)) => guild.language,
        _ => DEFAULT_LANG.to_owned(),
    }
}

async fn on_error(error: FrameworkError<'_, Data, Error>) {
    match error {
        FrameworkError::Command { error, ctx, .. } => {
            tracing::error!(command = %ctx.command().qualified_name, ?error, "Command failed");
            let lang = guild_lang(ctx.data(), ctx.guild_id()).await;
            // `send` falls back to a follow-up if the command already replied.
            if let Err(error) = reply(ctx, t(&lang, "errors.generic")).await {
                tracing::warn!(?error, "Could not report command error");
            }
        }
        other => {
            if let Err(error) = poise::builtins::on_error(other).await {
                tracing::error!(%error, "Error while handling framework error");
            }
        }
    }
}

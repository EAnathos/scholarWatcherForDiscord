use poise::serenity_prelude::{
    CreateActionRow, CreateInputText, CreateInteractionResponse, CreateModal, GuildChannel, InputTextStyle,
};
use poise::{ApplicationContext, CreateReply};

use crate::bot::custom_id::CustomId;
use crate::bot::embeds::{self, StatusView};
use crate::bot::{Context, Error, current_guild, reply, target_watch_channel};
use crate::i18n::{t, tr};
use crate::sources::SourceKind;
use crate::watch::Schedule;

#[derive(Debug, Clone, Copy, poise::ChoiceParameter)]
pub enum Language {
    #[name = "English"]
    En,
    #[name = "Français"]
    Fr,
}

impl Language {
    fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
        }
    }
}

fn mention(channel: &GuildChannel) -> String {
    format!("<#{}>", channel.id)
}

/// Configure bibliographic watch settings
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "MANAGE_GUILD",
    subcommands("channel", "schedule", "language", "sources", "apikey", "toggle", "status", "run"),
    subcommand_required
)]
pub async fn watch(_: Context<'_>) -> Result<(), Error> {
    Ok(())
}

// ── /watch channel ────────────────────────────────────────────────────────

/// Manage watch channels
#[poise::command(slash_command, subcommands("channel_add", "channel_remove", "channel_list"), subcommand_required)]
async fn channel(_: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// Add a notification channel
#[poise::command(slash_command, rename = "add")]
async fn channel_add(
    ctx: Context<'_>,
    #[description = "Target channel"]
    #[channel_types("Text")]
    channel: GuildChannel,
    #[description = "Optional label for this channel (e.g. \"ants\", \"ecology\")"] name: Option<String>,
) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let added = ctx.data().db.add_watch_channel(&guild.id, &channel.id.to_string(), name.as_deref()).await?;
    let key = if added.is_some() { "commands.watch.channel.added" } else { "commands.watch.channel.already_exists" };
    reply(ctx, tr(&guild.language, key, &[("channel", &mention(&channel))])).await
}

/// Remove a notification channel
#[poise::command(slash_command, rename = "remove")]
async fn channel_remove(
    ctx: Context<'_>,
    #[description = "Channel to remove"]
    #[channel_types("Text")]
    channel: GuildChannel,
) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let removed = ctx.data().db.remove_watch_channel(&guild.id, &channel.id.to_string()).await?;
    let key = if removed { "commands.watch.channel.removed" } else { "commands.watch.channel.not_found" };
    reply(ctx, tr(&guild.language, key, &[("channel", &mention(&channel))])).await
}

/// List all notification channels
#[poise::command(slash_command, rename = "list")]
async fn channel_list(ctx: Context<'_>) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let lang = &guild.language;
    let channels = ctx.data().db.watch_channel_summaries(&guild.id).await?;
    if channels.is_empty() {
        return reply(ctx, t(lang, "commands.watch.channel.none")).await;
    }

    let suffix = t(lang, "commands.watch.channel.keywords_suffix");
    let lines: Vec<String> = channels
        .iter()
        .map(|c| {
            format!(
                "• <#{}>{} ({} {suffix} · {})",
                c.channel_id,
                embeds::channel_label(c.name.as_deref()),
                c.keyword_count,
                embeds::source_names(&c.source_list())
            )
        })
        .collect();
    reply(ctx, format!("**{}**\n{}", t(lang, "commands.watch.channel.list_title"), lines.join("\n"))).await
}

// ── /watch schedule ───────────────────────────────────────────────────────

/// Configure check schedule
#[poise::command(slash_command, subcommands("schedule_hour", "schedule_cron"), subcommand_required)]
async fn schedule(_: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// Set daily check hour (UTC)
#[poise::command(slash_command, rename = "hour")]
async fn schedule_hour(
    ctx: Context<'_>,
    #[description = "Hour (0-23)"]
    #[min = 0]
    #[max = 23]
    hour: u8,
) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    set_schedule(ctx, &guild.id, &Schedule::daily_at(hour)).await?;
    reply(ctx, tr(&guild.language, "commands.watch.schedule.hour.success", &[("hour", &hour.to_string())])).await
}

/// Set a custom cron schedule
#[poise::command(slash_command, rename = "cron")]
async fn schedule_cron(ctx: Context<'_>, #[description = "Cron expression"] expression: String) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let expression = expression.trim();
    if expression.parse::<Schedule>().is_err() {
        return reply(ctx, t(&guild.language, "commands.watch.schedule.cron.invalid")).await;
    }
    set_schedule(ctx, &guild.id, expression).await?;
    reply(ctx, tr(&guild.language, "commands.watch.schedule.cron.success", &[("cron", expression)])).await
}

async fn set_schedule(ctx: Context<'_>, guild_id: &str, expression: &str) -> Result<(), Error> {
    ctx.data().db.set_cron_schedule(guild_id, expression).await?;
    if ctx.data().db.get_guild(guild_id).await?.is_some_and(|g| g.enabled) {
        ctx.data().scheduler.schedule(guild_id, expression)?;
    }
    Ok(())
}

// ── /watch language, sources ──────────────────────────────────────────────

/// Set the bot language for this server
#[poise::command(slash_command)]
async fn language(ctx: Context<'_>, #[description = "Language"] lang: Language) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let code = lang.code();
    ctx.data().db.set_language(&guild.id, code).await?;
    reply(ctx, tr(code, "commands.watch.language.success", &[("language", &code.to_uppercase())])).await
}

/// Choose which sources a watch channel uses
#[poise::command(slash_command)]
async fn sources(
    ctx: Context<'_>,
    #[description = "Source to toggle"] source: SourceKind,
    #[description = "Target watch channel (defaults to current channel)"]
    #[channel_types("Text")]
    channel: Option<GuildChannel>,
) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let lang = &guild.language;
    let Some(watch_channel) = target_watch_channel(ctx, &guild, channel).await? else { return Ok(()) };
    let mut enabled = watch_channel.source_list();

    if let Some(index) = enabled.iter().position(|s| *s == source) {
        if enabled.len() == 1 {
            return reply(ctx, t(lang, "commands.watch.sources.min_one")).await;
        }
        enabled.remove(index);
    } else {
        enabled.push(source);
    }
    ctx.data().db.set_channel_sources(watch_channel.id, &enabled).await?;

    let mention = format!("<#{}>", watch_channel.channel_id);
    let summary: Vec<String> =
        SourceKind::ALL.iter().map(|s| format!("{} {s}", if enabled.contains(s) { "✅" } else { "❌" })).collect();
    let title = tr(lang, "commands.watch.sources.updated", &[("channel", &mention)]);
    reply(ctx, format!("{title}\n{}", summary.join("\n"))).await
}

// ── /watch apikey ─────────────────────────────────────────────────────────

/// Manage SerpApi API key
#[poise::command(slash_command, subcommands("apikey_set", "apikey_usage"), subcommand_required)]
async fn apikey(_: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// Set your SerpApi API key
#[poise::command(slash_command, rename = "set")]
async fn apikey_set(ctx: ApplicationContext<'_, crate::bot::Data, Error>) -> Result<(), Error> {
    let lang = current_guild(ctx.into()).await?.language;
    let input =
        CreateInputText::new(InputTextStyle::Short, t(&lang, "commands.watch.apikey.input_label"), "apikey_value")
            .placeholder(t(&lang, "commands.watch.apikey.input_placeholder"))
            .required(true)
            .min_length(10)
            .max_length(100);
    let modal = CreateModal::new(CustomId::ApiKeyModal.to_string(), t(&lang, "commands.watch.apikey.modal_title"))
        .components(vec![CreateActionRow::InputText(input)]);

    ctx.interaction.create_response(ctx.serenity_context(), CreateInteractionResponse::Modal(modal)).await?;
    ctx.has_sent_initial_response.store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

/// Show SerpApi usage stats
#[poise::command(slash_command, rename = "usage")]
async fn apikey_usage(ctx: Context<'_>) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let lang = &guild.language;
    let Some(api_key) = ctx.data().serpapi().api_key(&guild)? else {
        return reply(ctx, t(lang, "commands.watch.apikey.no_key")).await;
    };

    ctx.defer_ephemeral().await?;
    match ctx.data().serpapi().account(&api_key).await {
        Some(account) => {
            ctx.send(CreateReply::default().embed(embeds::serpapi_usage(&account, lang)).ephemeral(true)).await?;
            Ok(())
        }
        None => reply(ctx, t(lang, "errors.generic")).await,
    }
}

// ── /watch toggle, status, run ────────────────────────────────────────────

/// Enable or disable the watch
#[poise::command(slash_command)]
async fn toggle(ctx: Context<'_>) -> Result<(), Error> {
    let guild = ctx.data().db.toggle_enabled(&current_guild(ctx).await?.id).await?;
    let key = if guild.enabled {
        ctx.data().scheduler.schedule(&guild.id, &guild.cron_schedule)?;
        "commands.watch.toggle.enabled"
    } else {
        ctx.data().scheduler.unschedule(&guild.id);
        "commands.watch.toggle.disabled"
    };
    reply(ctx, t(&guild.language, key)).await
}

/// Show current watch configuration
#[poise::command(slash_command)]
async fn status(ctx: Context<'_>) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let channels = ctx.data().db.watch_channel_summaries(&guild.id).await?;
    let view = StatusView {
        channels: &channels,
        cron_schedule: &guild.cron_schedule,
        language: &guild.language,
        enabled: guild.enabled,
        has_serpapi_key: guild.serp_api_key.is_some(),
    };
    ctx.send(CreateReply::default().embed(embeds::status(&view, &guild.language)).ephemeral(true)).await?;
    Ok(())
}

/// Force an immediate check (admin only)
#[poise::command(slash_command)]
async fn run(ctx: Context<'_>) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let lang = &guild.language;
    let channels = ctx.data().db.watch_channel_summaries(&guild.id).await?;
    if channels.is_empty() {
        return reply(ctx, t(lang, "commands.watch.run.no_channel")).await;
    }
    // A channel can run if it has keywords, or a source that needs none.
    if !channels.iter().any(|c| c.keyword_count > 0 || c.source_list().iter().any(|s| !s.uses_keywords())) {
        return reply(ctx, t(lang, "commands.watch.run.no_keywords")).await;
    }

    reply(ctx, t(lang, "commands.watch.run.started")).await?;
    let count = ctx.data().scheduler.runner().run_guild(&guild.id).await?;
    let message = if count > 0 {
        tr(lang, "commands.watch.run.completed", &[("count", &count.to_string())])
    } else {
        t(lang, "commands.watch.run.no_results")
    };
    reply(ctx, message).await
}

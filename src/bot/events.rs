//! Non-command gateway events.

use anyhow::Result;
use poise::serenity_prelude::{self as serenity, ChannelType, CreateMessage, FullEvent, Interaction};

use super::{Data, Error, components, embeds};

pub async fn handle(framework: poise::FrameworkContext<'_, Data, Error>, event: &FullEvent) -> Result<(), Error> {
    let ctx = framework.serenity_context;
    let data = framework.user_data;

    match event {
        FullEvent::InteractionCreate { interaction } => {
            let result = match interaction {
                Interaction::Component(i) if i.guild_id.is_some() => components::handle_component(ctx, data, i).await,
                Interaction::Modal(i) if i.guild_id.is_some() => components::handle_modal(ctx, data, i).await,
                _ => Ok(()),
            };
            if let Err(error) = result {
                tracing::error!(?error, "Interaction handler failed");
                components::report_error(ctx, data, interaction).await;
            }
        }
        // `is_new` is only set when the bot joins, not on startup.
        FullEvent::GuildCreate { guild, is_new: Some(true) } => {
            if let Err(error) = welcome(ctx, data, guild).await {
                tracing::error!(guild_id = %guild.id, ?error, "Failed to welcome guild");
            }
        }
        // `unavailable` means a Discord outage, not a removal.
        FullEvent::GuildDelete { incomplete, .. } if !incomplete.unavailable => {
            let guild_id = incomplete.id.to_string();
            data.scheduler.unschedule(&guild_id);
            if let Err(error) = data.db.disable_guild(&guild_id).await {
                tracing::error!(%guild_id, ?error, "Failed to disable guild");
            }
        }
        _ => {}
    }
    Ok(())
}

/// Posts the welcome message in the first text channel the bot can write to.
async fn welcome(ctx: &serenity::Context, data: &Data, guild: &serenity::Guild) -> Result<()> {
    let lang = data.db.get_or_create_guild(&guild.id.to_string()).await?.language;
    let bot_id = ctx.cache.current_user().id;
    let me = guild.member(ctx, bot_id).await?;

    let mut channels: Vec<_> = guild
        .channels
        .values()
        .filter(|c| c.kind == ChannelType::Text && guild.user_permissions_in(c, &me).send_messages())
        .collect();
    channels.sort_by_key(|c| (c.position, c.id));

    if let Some(channel) = channels.first() {
        channel.send_message(ctx, CreateMessage::new().embed(embeds::welcome(&lang))).await?;
    }
    Ok(())
}

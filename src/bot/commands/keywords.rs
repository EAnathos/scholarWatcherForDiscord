use poise::CreateReply;
use poise::serenity_prelude::GuildChannel;

use crate::bot::{Context, Error, current_guild, embeds, target_watch_channel};

/// Manage watch keywords for a channel
#[poise::command(slash_command, guild_only, default_member_permissions = "MANAGE_GUILD")]
pub async fn keywords(
    ctx: Context<'_>,
    #[description = "Target watch channel (defaults to current channel)"]
    #[channel_types("Text")]
    channel: Option<GuildChannel>,
) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let Some(watch_channel) = target_watch_channel(ctx, &guild, channel).await? else { return Ok(()) };

    let lang = &guild.language;
    let page = ctx.data().db.keyword_page(watch_channel.id, 1).await?;
    ctx.send(
        CreateReply::default()
            .embed(embeds::keywords(&page, lang, Some(&watch_channel.channel_id)))
            .components(embeds::keyword_buttons(&page, lang, watch_channel.id))
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

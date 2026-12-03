use poise::CreateReply;
use poise::serenity_prelude::GuildChannel;

use crate::bot::{Context, Error, current_guild, embeds, reply};
use crate::i18n::tr;

/// Manage watch keywords for a channel
#[poise::command(slash_command, guild_only, default_member_permissions = "MANAGE_GUILD")]
pub async fn keywords(
    ctx: Context<'_>,
    #[description = "Target watch channel (defaults to current channel)"]
    #[channel_types("Text")]
    channel: Option<GuildChannel>,
) -> Result<(), Error> {
    let guild = current_guild(ctx).await?;
    let lang = &guild.language;
    let channel_id = channel.map_or(ctx.channel_id(), |c| c.id).to_string();

    let Some(watch_channel) = ctx.data().db.get_watch_channel(&guild.id, &channel_id).await? else {
        let mention = format!("<#{channel_id}>");
        return reply(ctx, tr(lang, "commands.keywords.not_a_watch_channel", &[("channel", &mention)])).await;
    };

    let page = ctx.data().db.keyword_page(watch_channel.id, 1).await?;
    ctx.send(
        CreateReply::default()
            .embed(embeds::keywords(&page, lang, Some(&channel_id)))
            .components(embeds::keyword_buttons(&page, lang, watch_channel.id))
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

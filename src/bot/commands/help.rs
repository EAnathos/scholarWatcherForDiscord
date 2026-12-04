use poise::CreateReply;
use poise::serenity_prelude::CreateEmbed;

use crate::bot::embeds::COLOR_BLURPLE;
use crate::bot::{Context, Error, current_guild};
use crate::i18n::t;

const WIKI_URL: &str = "https://github.com/EAnathos/scholarWatcherForDiscord/wiki";
const REPO_URL: &str = "https://github.com/EAnathos/scholarWatcherForDiscord";
const PRIVACY_URL: &str = "https://eanathos.github.io/scholarWatcherForDiscord/privacy.html";
const TOS_URL: &str = "https://eanathos.github.io/scholarWatcherForDiscord/tos.html";

/// Show bot commands and useful links
#[poise::command(slash_command, guild_only)]
pub async fn help(ctx: Context<'_>) -> Result<(), Error> {
    let lang = current_guild(ctx).await?.language;
    let lines = |entries: &[(&str, &str)]| {
        entries
            .iter()
            .map(|(usage, key)| format!("`{usage}` — {}", t(&lang, &format!("commands.help.fields.{key}"))))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let link = |key: &str, url: &str| format!("[{}]({url})", t(&lang, &format!("commands.help.fields.{key}")));

    let embed = CreateEmbed::new()
        .title(t(&lang, "commands.help.title"))
        .description(t(&lang, "commands.help.description"))
        .color(COLOR_BLURPLE)
        .field(
            t(&lang, "commands.help.fields.getting_started"),
            lines(&[
                ("/watch apikey set", "apikey_desc"),
                ("/watch channel add #channel", "channel_add_desc"),
                ("/keywords", "keywords_desc"),
                ("/watch toggle", "toggle_desc"),
            ]),
            false,
        )
        .field(
            t(&lang, "commands.help.fields.configuration"),
            lines(&[
                ("/watch status", "status_desc"),
                ("/watch schedule hour <0-23>", "schedule_desc"),
                ("/watch language <en|fr>", "language_desc"),
                ("/watch sources <source> [#channel]", "sources_desc"),
                ("/watch run", "run_desc"),
            ]),
            false,
        )
        .field(
            t(&lang, "commands.help.fields.links"),
            [
                link("documentation", WIKI_URL),
                link("source_code", REPO_URL),
                link("privacy_policy", PRIVACY_URL),
                link("terms_of_service", TOS_URL),
            ]
            .join(" · "),
            false,
        );

    ctx.send(CreateReply::default().embed(embed).ephemeral(true)).await?;
    Ok(())
}

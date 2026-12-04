//! Embeds and message components shared by commands and watch runs.

use chrono::Utc;
use poise::serenity_prelude::{ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateEmbedFooter};

use super::custom_id::CustomId;
use crate::db::{KeywordPage, NewArticle, WatchChannelSummary};
use crate::i18n::{t, tr};
use crate::sources::{SerpApiAccount, SourceKind};

const EMBED_CHAR_LIMIT: usize = 6000;
const MAX_FIELDS: usize = 25;
const FIELD_NAME_LIMIT: usize = 256;
const FIELD_VALUE_LIMIT: usize = 1024;
const USAGE_BAR_LENGTH: usize = 20;

pub const COLOR_BLURPLE: u32 = 0x5865f2;
const COLOR_BLUE: u32 = 0x4285f4;
const COLOR_GREEN: u32 = 0x43b581;
const COLOR_RED: u32 = 0xf04747;
const COLOR_KEYWORDS: u32 = 0x7289da;

fn truncate(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

fn yes_no(value: bool, lang: &str) -> String {
    t(lang, if value { "commands.watch.status.yes" } else { "commands.watch.status.no" })
}

pub fn notification(articles: &[NewArticle], lang: &str) -> CreateEmbed {
    let date_format = if lang == "fr" { "%d/%m/%Y" } else { "%-m/%-d/%Y" };
    let footer = format!("ScholarWatcher • {}", Utc::now().format(date_format));
    let title = t(lang, "embeds.notification.title");
    let link_label = t(lang, "embeds.notification.link");

    // Keep room for the footer and its "+N article(s)" suffix.
    let mut used = title.chars().count() + footer.chars().count() + 20;
    let mut embed = CreateEmbed::new().title(title).color(COLOR_BLUE);
    let mut added = 0;

    for article in articles.iter().take(MAX_FIELDS) {
        let name = truncate(&article.title, FIELD_NAME_LIMIT);
        let value = truncate(&format!("[{link_label}]({})", article.link), FIELD_VALUE_LIMIT);
        let size = name.chars().count() + value.chars().count();
        if used + size > EMBED_CHAR_LIMIT {
            break;
        }
        embed = embed.field(name, value, false);
        used += size;
        added += 1;
    }

    let omitted = articles.len() - added;
    let footer = if omitted > 0 { format!("{footer} • +{omitted} article(s)") } else { footer };
    embed.footer(CreateEmbedFooter::new(footer))
}

pub fn welcome(lang: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title(t(lang, "embeds.welcome.title"))
        .description(t(lang, "embeds.welcome.description"))
        .color(COLOR_GREEN)
}

/// Keyword list of a watch channel. `channel_id` adds a mention on top.
pub fn keywords(page: &KeywordPage, lang: &str, channel_id: Option<&str>) -> CreateEmbed {
    let prefix = channel_id.map(|id| format!("<#{id}>\n\n")).unwrap_or_default();
    let list = if page.keywords.is_empty() {
        t(lang, "commands.keywords.list.empty")
    } else {
        page.keywords
            .iter()
            .zip(page.first_position()..)
            .map(|(keyword, position)| format!("`{position}`. {keyword}"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let mut embed = CreateEmbed::new()
        .title(t(lang, "commands.keywords.list.title"))
        .description(prefix + &list)
        .color(COLOR_KEYWORDS);
    if page.total_pages > 1 {
        let (current, total) = (page.page.to_string(), page.total_pages.to_string());
        embed = embed.footer(CreateEmbedFooter::new(tr(
            lang,
            "commands.keywords.list.page",
            &[("current", &current), ("total", &total)],
        )));
    }
    embed
}

/// Add / remove buttons, plus pagination when there is more than one page.
pub fn keyword_buttons(page: &KeywordPage, lang: &str, watch_channel_id: i32) -> Vec<CreateActionRow> {
    let mut rows = vec![CreateActionRow::Buttons(vec![
        CreateButton::new(CustomId::AddKeyword { watch_channel_id }.to_string())
            .label(t(lang, "commands.keywords.add.button"))
            .style(ButtonStyle::Success),
        CreateButton::new(CustomId::RemoveKeyword { watch_channel_id }.to_string())
            .label(t(lang, "commands.keywords.remove.button"))
            .style(ButtonStyle::Danger),
    ])];

    if page.total_pages > 1 {
        let current = page.page;
        rows.push(CreateActionRow::Buttons(vec![
            CreateButton::new(CustomId::KeywordPage { watch_channel_id, page: current - 1 }.to_string())
                .label("◀")
                .style(ButtonStyle::Secondary)
                .disabled(current <= 1),
            CreateButton::new(CustomId::KeywordPage { watch_channel_id, page: current + 1 }.to_string())
                .label("▶")
                .style(ButtonStyle::Secondary)
                .disabled(current >= page.total_pages),
        ]));
    }
    rows
}

pub struct StatusView<'a> {
    pub channels: &'a [WatchChannelSummary],
    pub cron_schedule: &'a str,
    pub language: &'a str,
    pub enabled: bool,
    pub has_serpapi_key: bool,
}

pub fn status(view: &StatusView<'_>, lang: &str) -> CreateEmbed {
    let channels = if view.channels.is_empty() {
        t(lang, "commands.watch.status.not_set")
    } else {
        view.channels
            .iter()
            .map(|c| {
                let sources = source_names(&c.source_list());
                format!("<#{}>{} ({} · {sources})", c.channel_id, channel_label(c.name.as_deref()), c.keyword_count)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let total_keywords: i64 = view.channels.iter().map(|c| c.keyword_count).sum();

    CreateEmbed::new()
        .title(t(lang, "commands.watch.status.title"))
        .color(if view.enabled { COLOR_GREEN } else { COLOR_RED })
        .field(t(lang, "commands.watch.status.channels"), channels, false)
        .field(t(lang, "commands.watch.status.schedule"), format!("`{}`", view.cron_schedule), true)
        .field(t(lang, "commands.watch.status.language"), view.language.to_uppercase(), true)
        .field(t(lang, "commands.watch.status.active"), yes_no(view.enabled, lang), true)
        .field(t(lang, "commands.watch.status.keywords_count"), total_keywords.to_string(), true)
        .field(t(lang, "commands.watch.status.api_key"), yes_no(view.has_serpapi_key, lang), true)
}

/// Human-readable list of sources, e.g. `serpapi, antcat`.
pub fn source_names(sources: &[SourceKind]) -> String {
    sources.iter().copied().map(SourceKind::as_str).collect::<Vec<_>>().join(", ")
}

/// ` — *name*` suffix for labelled watch channels.
pub fn channel_label(name: Option<&str>) -> String {
    name.map(|n| format!(" — *{n}*")).unwrap_or_default()
}

pub fn serpapi_usage(account: &SerpApiAccount, lang: &str) -> CreateEmbed {
    let used = account.this_month_usage.unwrap_or(0).max(0);
    let remaining = account.total_searches_left.unwrap_or(0).max(0);
    let total = used + remaining;

    CreateEmbed::new()
        .title(t(lang, "commands.watch.apikey.usage_title"))
        .color(COLOR_BLUE)
        .field(t(lang, "commands.watch.apikey.plan"), account.plan_name.as_deref().unwrap_or("—"), true)
        .description(format!(
            "{}\n**{remaining}** / {total} {}",
            usage_bar(used, total),
            t(lang, "commands.watch.apikey.remaining").to_lowercase()
        ))
}

fn usage_bar(used: i64, total: i64) -> String {
    let used_blocks =
        if total <= 0 { 0 } else { ((used as f64 / total as f64) * USAGE_BAR_LENGTH as f64).round() as usize };
    "🟥".repeat(used_blocks) + &"🟩".repeat(USAGE_BAR_LENGTH - used_blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_bar_scales_to_quota() {
        assert_eq!(usage_bar(0, 0), "🟩".repeat(20));
        assert_eq!(usage_bar(25, 100), "🟥".repeat(5) + &"🟩".repeat(15));
        assert_eq!(usage_bar(100, 100), "🟥".repeat(20));
    }
}

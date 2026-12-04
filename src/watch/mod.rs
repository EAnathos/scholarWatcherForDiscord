//! Watch runs: query the sources enabled on each watch channel of a guild,
//! drop already notified articles, and post the rest. Runs are triggered by
//! the per-guild [`Scheduler`] or manually with `/watch run`.

mod schedule;
mod scheduler;

use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use poise::serenity_prelude::{ChannelId, CreateMessage, Http};

pub use schedule::Schedule;
pub use scheduler::Scheduler;

use crate::bot::embeds;
use crate::db::{Db, Guild, NewArticle, WatchChannel};
use crate::sources::{SourceKind, Sources};

pub struct Runner {
    db: Db,
    sources: Sources,
    discord: Arc<Http>,
}

impl Runner {
    pub fn new(db: Db, sources: Sources, discord: Arc<Http>) -> Self {
        Self { db, sources, discord }
    }

    pub fn sources(&self) -> &Sources {
        &self.sources
    }

    /// Runs the watch for every channel of a guild and returns the number of
    /// new articles posted.
    pub async fn run_guild(&self, guild_id: &str) -> Result<usize> {
        let started = Instant::now();
        let Some(guild) = self.db.get_guild(guild_id).await?.filter(|g| g.enabled) else {
            tracing::debug!(guild_id, "Guild disabled, skipping");
            return Ok(0);
        };
        let channels = self.db.watch_channels(guild_id).await?;
        let mut total = 0;

        // Guild-wide feeds: one query per run, posted to every channel that enables them.
        for source in SourceKind::ALL.into_iter().filter(|s| !s.uses_keywords()) {
            let targets: Vec<&WatchChannel> = channels.iter().filter(|c| c.source_list().contains(&source)).collect();
            if !targets.is_empty() {
                let found = self.search(&guild, source, &[]).await;
                total += self.deliver(&guild, &targets, found).await?;
            }
        }

        // Keyword sources: one query per channel, with that channel's keywords.
        for channel in &channels {
            let sources: Vec<SourceKind> = channel.source_list().into_iter().filter(|s| s.uses_keywords()).collect();
            if sources.is_empty() {
                continue;
            }
            let keywords = self.db.keyword_values(channel.id).await?;
            if keywords.is_empty() {
                tracing::debug!(guild_id, channel_id = %channel.channel_id, "No keywords, skipping");
                continue;
            }
            tracing::info!(
                guild_id, channel_id = %channel.channel_id,
                keywords = keywords.len(), ?sources, "Running search for channel"
            );
            let mut found = Vec::new();
            for source in sources {
                found.extend(self.search(&guild, source, &keywords).await);
            }
            total += self.deliver(&guild, &[channel], found).await?;
        }

        tracing::info!(guild_id, total, elapsed_ms = started.elapsed().as_millis() as u64, "Guild run complete");
        Ok(total)
    }

    /// Queries one source, logging failures so that other sources still run.
    async fn search(&self, guild: &Guild, source: SourceKind, keywords: &[String]) -> Vec<NewArticle> {
        self.sources.search(source, guild, keywords).await.unwrap_or_else(|error| {
            tracing::error!(guild_id = %guild.id, %source, ?error, "Source search failed");
            Vec::new()
        })
    }

    /// Posts the articles not yet notified in this guild to `channels`, and
    /// returns how many were posted.
    async fn deliver(&self, guild: &Guild, channels: &[&WatchChannel], found: Vec<NewArticle>) -> Result<usize> {
        let articles = self.db.filter_new_articles(&guild.id, found).await?;
        if articles.is_empty() {
            tracing::info!(guild_id = %guild.id, "No new articles");
            return Ok(0);
        }

        let mut posted = false;
        for channel in channels {
            posted |= self.post(guild, channel, &articles).await;
        }
        // Articles are marked as notified even if posting fails, so that a
        // deleted or inaccessible channel does not replay them forever.
        self.db.mark_notified(&guild.id, &articles).await?;
        Ok(if posted { articles.len() } else { 0 })
    }

    async fn post(&self, guild: &Guild, channel: &WatchChannel, articles: &[NewArticle]) -> bool {
        let Ok(channel_id) = channel.channel_id.parse::<ChannelId>() else {
            tracing::warn!(guild_id = %guild.id, channel_id = %channel.channel_id, "Invalid channel ID");
            return false;
        };
        let message = CreateMessage::new().embed(embeds::notification(articles, &guild.language));
        match channel_id.send_message(&self.discord, message).await {
            Ok(_) => true,
            Err(error) => {
                tracing::error!(guild_id = %guild.id, %channel_id, %error, "Failed to post notification");
                false
            }
        }
    }
}

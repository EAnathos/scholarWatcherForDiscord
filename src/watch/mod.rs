//! Watch runs: query each enabled source for every watch channel of a guild,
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
use crate::sources::Sources;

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
    /// articles posted.
    pub async fn run_guild(&self, guild_id: &str) -> Result<usize> {
        let started = Instant::now();
        let Some(guild) = self.db.get_guild(guild_id).await?.filter(|g| g.enabled) else {
            tracing::debug!(guild_id, "Guild disabled, skipping");
            return Ok(0);
        };

        let mut total = 0;
        for channel in self.db.watch_channels(guild_id).await? {
            total += self.run_channel(&guild, &channel).await?;
        }
        tracing::info!(guild_id, total, elapsed_ms = started.elapsed().as_millis() as u64, "Guild run complete");
        Ok(total)
    }

    async fn run_channel(&self, guild: &Guild, channel: &WatchChannel) -> Result<usize> {
        let keywords = self.db.keyword_values(channel.id).await?;
        if keywords.is_empty() {
            tracing::debug!(guild_id = %guild.id, channel_id = %channel.channel_id, "No keywords, skipping");
            return Ok(0);
        }

        let sources = guild.source_list();
        tracing::info!(
            guild_id = %guild.id, channel_id = %channel.channel_id,
            keywords = keywords.len(), ?sources, "Running search for channel"
        );

        let mut found = Vec::new();
        for source in sources {
            match self.sources.search(source, guild, &keywords).await {
                Ok(articles) => found.extend(articles),
                Err(error) => tracing::error!(guild_id = %guild.id, %source, ?error, "Source search failed"),
            }
        }

        let articles = self.db.filter_new_articles(&guild.id, found).await?;
        if articles.is_empty() {
            tracing::info!(guild_id = %guild.id, channel_id = %channel.channel_id, "No new articles");
            return Ok(0);
        }

        // Articles are marked as notified even if posting fails, so that a
        // deleted or inaccessible channel does not replay them forever.
        let posted = self.post(guild, channel, &articles).await;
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

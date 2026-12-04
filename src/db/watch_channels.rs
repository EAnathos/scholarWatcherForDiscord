use anyhow::Result;

use super::Db;
use crate::sources::SourceKind;

#[derive(Debug, Clone, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
pub struct WatchChannel {
    pub id: i32,
    pub channel_id: String,
    sources: String,
}

impl WatchChannel {
    /// Sources enabled on this channel, in configuration order.
    pub fn source_list(&self) -> Vec<SourceKind> {
        SourceKind::parse_list(&self.sources)
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
pub struct WatchChannelSummary {
    pub channel_id: String,
    pub name: Option<String>,
    pub keyword_count: i64,
    sources: String,
}

impl WatchChannelSummary {
    pub fn source_list(&self) -> Vec<SourceKind> {
        SourceKind::parse_list(&self.sources)
    }
}

impl Db {
    /// Returns `None` if the channel is already watched.
    pub async fn add_watch_channel(
        &self,
        guild_id: &str,
        channel_id: &str,
        name: Option<&str>,
    ) -> Result<Option<WatchChannel>> {
        Ok(sqlx::query_as(
            r#"INSERT INTO "WatchChannel" ("guildId", "channelId", "name") VALUES ($1, $2, $3)
               ON CONFLICT ("guildId", "channelId") DO NOTHING
               RETURNING "id", "channelId", "sources""#,
        )
        .bind(guild_id)
        .bind(channel_id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Returns whether a channel was removed. Its keywords are deleted in cascade.
    pub async fn remove_watch_channel(&self, guild_id: &str, channel_id: &str) -> Result<bool> {
        let result = sqlx::query(r#"DELETE FROM "WatchChannel" WHERE "guildId" = $1 AND "channelId" = $2"#)
            .bind(guild_id)
            .bind(channel_id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn get_watch_channel(&self, guild_id: &str, channel_id: &str) -> Result<Option<WatchChannel>> {
        Ok(sqlx::query_as(
            r#"SELECT "id", "channelId", "sources" FROM "WatchChannel"
               WHERE "guildId" = $1 AND "channelId" = $2"#,
        )
        .bind(guild_id)
        .bind(channel_id)
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Looks a watch channel up by ID, only if it belongs to `guild_id`.
    pub async fn get_watch_channel_by_id(&self, guild_id: &str, id: i32) -> Result<Option<WatchChannel>> {
        Ok(sqlx::query_as(
            r#"SELECT "id", "channelId", "sources" FROM "WatchChannel"
               WHERE "guildId" = $1 AND "id" = $2"#,
        )
        .bind(guild_id)
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn watch_channels(&self, guild_id: &str) -> Result<Vec<WatchChannel>> {
        Ok(sqlx::query_as(
            r#"SELECT "id", "channelId", "sources" FROM "WatchChannel"
               WHERE "guildId" = $1 ORDER BY "id""#,
        )
        .bind(guild_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn set_channel_sources(&self, watch_channel_id: i32, sources: &[SourceKind]) -> Result<()> {
        sqlx::query(r#"UPDATE "WatchChannel" SET "sources" = $2 WHERE "id" = $1"#)
            .bind(watch_channel_id)
            .bind(SourceKind::join(sources))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn watch_channel_summaries(&self, guild_id: &str) -> Result<Vec<WatchChannelSummary>> {
        Ok(sqlx::query_as(
            r#"SELECT wc."channelId", wc."name", wc."sources", COUNT(k."id") AS "keywordCount"
               FROM "WatchChannel" wc LEFT JOIN "Keyword" k ON k."watchChannelId" = wc."id"
               WHERE wc."guildId" = $1
               GROUP BY wc."id" ORDER BY wc."id""#,
        )
        .bind(guild_id)
        .fetch_all(&self.pool)
        .await?)
    }
}

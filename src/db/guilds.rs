use anyhow::Result;

use super::Db;
use crate::sources::SourceKind;

#[derive(Debug, Clone, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
pub struct Guild {
    pub id: String,
    pub cron_schedule: String,
    pub language: String,
    pub enabled: bool,
    pub sources: String,
    pub antcat_last_ref_id: i32,
    pub serp_api_key: Option<String>,
}

impl Guild {
    /// Enabled sources, in configuration order. Unknown names are ignored.
    pub fn source_list(&self) -> Vec<SourceKind> {
        self.sources.split(',').filter_map(|s| s.parse().ok()).collect()
    }
}

const COLUMNS: &str = r#""id", "cronSchedule", "language", "enabled", "sources", "antcatLastRefId", "serpApiKey""#;

impl Db {
    pub async fn get_guild(&self, id: &str) -> Result<Option<Guild>> {
        let sql = format!(r#"SELECT {COLUMNS} FROM "Guild" WHERE "id" = $1"#);
        Ok(sqlx::query_as(&sql).bind(id).fetch_optional(&self.pool).await?)
    }

    pub async fn get_or_create_guild(&self, id: &str) -> Result<Guild> {
        sqlx::query(r#"INSERT INTO "Guild" ("id", "updatedAt") VALUES ($1, NOW()) ON CONFLICT ("id") DO NOTHING"#)
            .bind(id)
            .execute(&self.pool)
            .await?;
        let sql = format!(r#"SELECT {COLUMNS} FROM "Guild" WHERE "id" = $1"#);
        Ok(sqlx::query_as(&sql).bind(id).fetch_one(&self.pool).await?)
    }

    /// Enabled guilds that have at least one watch channel.
    pub async fn enabled_guilds(&self) -> Result<Vec<Guild>> {
        let sql = format!(
            r#"SELECT {COLUMNS} FROM "Guild" g
               WHERE g."enabled" AND EXISTS (SELECT 1 FROM "WatchChannel" wc WHERE wc."guildId" = g."id")"#
        );
        Ok(sqlx::query_as(&sql).fetch_all(&self.pool).await?)
    }

    pub async fn set_cron_schedule(&self, id: &str, cron: &str) -> Result<()> {
        self.update_guild(id, r#""cronSchedule" = $2"#, cron).await
    }

    pub async fn set_language(&self, id: &str, language: &str) -> Result<()> {
        self.update_guild(id, r#""language" = $2"#, language).await
    }

    pub async fn set_sources(&self, id: &str, sources: &[SourceKind]) -> Result<()> {
        let joined = sources.iter().copied().map(SourceKind::as_str).collect::<Vec<_>>().join(",");
        self.update_guild(id, r#""sources" = $2"#, &joined).await
    }

    /// Stores an already encrypted SerpApi key.
    pub async fn set_serpapi_key(&self, id: &str, encrypted_key: &str) -> Result<()> {
        self.update_guild(id, r#""serpApiKey" = $2"#, encrypted_key).await
    }

    pub async fn set_antcat_cursor(&self, id: &str, last_ref_id: i32) -> Result<()> {
        sqlx::query(r#"UPDATE "Guild" SET "antcatLastRefId" = $2, "updatedAt" = NOW() WHERE "id" = $1"#)
            .bind(id)
            .bind(last_ref_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Flips the `enabled` flag and returns the updated guild.
    pub async fn toggle_enabled(&self, id: &str) -> Result<Guild> {
        self.get_or_create_guild(id).await?;
        let sql = format!(
            r#"UPDATE "Guild" SET "enabled" = NOT "enabled", "updatedAt" = NOW() WHERE "id" = $1 RETURNING {COLUMNS}"#
        );
        Ok(sqlx::query_as(&sql).bind(id).fetch_one(&self.pool).await?)
    }

    pub async fn disable_guild(&self, id: &str) -> Result<()> {
        sqlx::query(r#"UPDATE "Guild" SET "enabled" = false, "updatedAt" = NOW() WHERE "id" = $1"#)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn update_guild(&self, id: &str, assignment: &str, value: &str) -> Result<()> {
        let sql = format!(r#"UPDATE "Guild" SET {assignment}, "updatedAt" = NOW() WHERE "id" = $1"#);
        sqlx::query(&sql).bind(id).bind(value).execute(&self.pool).await?;
        Ok(())
    }
}

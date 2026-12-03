use anyhow::Result;

use super::Db;

pub const KEYWORDS_PER_PAGE: i64 = 25;

#[derive(Debug, Clone)]
pub struct KeywordPage {
    pub keywords: Vec<String>,
    /// 1-based, clamped to `1..=total_pages`.
    pub page: i64,
    pub total_pages: i64,
}

impl KeywordPage {
    /// 1-based position of the first keyword of this page in the full list.
    pub fn first_position(&self) -> i64 {
        (self.page - 1) * KEYWORDS_PER_PAGE + 1
    }
}

impl Db {
    /// Returns `false` if the keyword already exists on this channel.
    pub async fn add_keyword(&self, watch_channel_id: i32, value: &str) -> Result<bool> {
        let result = sqlx::query(
            r#"INSERT INTO "Keyword" ("watchChannelId", "value") VALUES ($1, $2)
               ON CONFLICT ("watchChannelId", "value") DO NOTHING"#,
        )
        .bind(watch_channel_id)
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    /// Removes the keyword at a 1-based `position` (as displayed in the list).
    /// Returns whether a keyword was removed.
    pub async fn remove_keyword_at(&self, watch_channel_id: i32, position: i64) -> Result<bool> {
        let result = sqlx::query(
            r#"DELETE FROM "Keyword" WHERE "id" = (
                   SELECT "id" FROM "Keyword" WHERE "watchChannelId" = $1
                   ORDER BY "id" OFFSET $2 LIMIT 1
               )"#,
        )
        .bind(watch_channel_id)
        .bind(position - 1)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn keyword_values(&self, watch_channel_id: i32) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(r#"SELECT "value" FROM "Keyword" WHERE "watchChannelId" = $1 ORDER BY "id""#)
            .bind(watch_channel_id)
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn keyword_page(&self, watch_channel_id: i32, page: i64) -> Result<KeywordPage> {
        let total: i64 = sqlx::query_scalar(r#"SELECT COUNT(*) FROM "Keyword" WHERE "watchChannelId" = $1"#)
            .bind(watch_channel_id)
            .fetch_one(&self.pool)
            .await?;
        let total_pages = ((total + KEYWORDS_PER_PAGE - 1) / KEYWORDS_PER_PAGE).max(1);
        let page = page.clamp(1, total_pages);

        let keywords = sqlx::query_scalar(
            r#"SELECT "value" FROM "Keyword" WHERE "watchChannelId" = $1
               ORDER BY "id" OFFSET $2 LIMIT $3"#,
        )
        .bind(watch_channel_id)
        .bind((page - 1) * KEYWORDS_PER_PAGE)
        .bind(KEYWORDS_PER_PAGE)
        .fetch_all(&self.pool)
        .await?;

        Ok(KeywordPage { keywords, page, total_pages })
    }
}

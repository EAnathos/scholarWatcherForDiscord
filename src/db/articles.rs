use std::collections::HashSet;

use anyhow::Result;

use super::Db;

/// An article returned by a source, before deduplication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewArticle {
    /// Stable identifier used for deduplication, unique per guild.
    pub external_id: String,
    pub source: &'static str,
    pub title: String,
    pub authors: Option<String>,
    pub year: Option<i32>,
    pub link: String,
    pub doi: Option<String>,
}

impl Db {
    /// Keeps only the articles never notified in this guild.
    pub async fn filter_new_articles(&self, guild_id: &str, articles: Vec<NewArticle>) -> Result<Vec<NewArticle>> {
        if articles.is_empty() {
            return Ok(articles);
        }
        let ids: Vec<&str> = articles.iter().map(|a| a.external_id.as_str()).collect();
        let known: HashSet<String> =
            sqlx::query_scalar(r#"SELECT "externalId" FROM "Article" WHERE "guildId" = $1 AND "externalId" = ANY($2)"#)
                .bind(guild_id)
                .bind(&ids)
                .fetch_all(&self.pool)
                .await?
                .into_iter()
                .collect();

        let mut seen = HashSet::new();
        Ok(articles
            .into_iter()
            .filter(|a| !known.contains(&a.external_id) && seen.insert(a.external_id.clone()))
            .collect())
    }

    pub async fn mark_notified(&self, guild_id: &str, articles: &[NewArticle]) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for a in articles {
            sqlx::query(
                r#"INSERT INTO "Article" ("guildId", "externalId", "source", "title", "authors", "year", "link", "doi")
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                   ON CONFLICT ("guildId", "externalId") DO NOTHING"#,
            )
            .bind(guild_id)
            .bind(&a.external_id)
            .bind(a.source)
            .bind(&a.title)
            .bind(&a.authors)
            .bind(a.year)
            .bind(&a.link)
            .bind(&a.doi)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

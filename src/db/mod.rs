//! PostgreSQL access. Table and column names keep the camelCase naming
//! inherited from the original Prisma schema.

mod articles;
mod guilds;
mod keywords;
#[cfg(test)]
mod tests;
mod watch_channels;

use std::time::Duration;

use anyhow::Result;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

pub use articles::NewArticle;
pub use guilds::Guild;
pub use keywords::KeywordPage;
pub use watch_channels::{WatchChannel, WatchChannelSummary};

#[derive(Clone)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    /// Connects and applies pending migrations from `migrations/`.
    pub async fn connect(url: &str) -> Result<Self> {
        let pool =
            PgPoolOptions::new().max_connections(5).acquire_timeout(Duration::from_secs(10)).connect(url).await?;
        sqlx::migrate!().run(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

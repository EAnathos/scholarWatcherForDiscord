//! Integration tests against a real PostgreSQL server.
//!
//! They run only when `TEST_DATABASE_URL` points to a server where the user
//! may create databases (e.g. `postgresql://postgres:test@localhost:5432/postgres`);
//! each test works in its own throwaway database.

use sqlx::{Connection, Executor, PgConnection};

use super::*;
use crate::sources::SourceKind;

const LEGACY_PRISMA_SCHEMA: &str = include_str!("../../tests/fixtures/prisma_schema.sql");

struct TestDb {
    admin_url: String,
    name: String,
    url: String,
}

impl TestDb {
    async fn create() -> Option<Self> {
        let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("TEST_DATABASE_URL not set, skipping database test");
            return None;
        };
        let name = format!("sw_test_{}", rand::random::<u32>());
        let mut admin = PgConnection::connect(&admin_url).await.unwrap();
        admin.execute(format!(r#"CREATE DATABASE "{name}""#).as_str()).await.unwrap();

        let (base, _) = admin_url.rsplit_once('/').unwrap();
        let url = format!("{base}/{name}");
        Some(Self { admin_url, name, url })
    }

    async fn drop(self, db: Db) {
        db.close().await;
        let mut admin = PgConnection::connect(&self.admin_url).await.unwrap();
        admin.execute(format!(r#"DROP DATABASE "{}""#, self.name).as_str()).await.unwrap();
    }
}

fn article(id: &str) -> NewArticle {
    NewArticle {
        external_id: id.into(),
        source: "serpapi",
        title: format!("Article {id}"),
        authors: Some("Doe, J.".into()),
        year: Some(2026),
        link: format!("https://example.com/{id}"),
        doi: None,
    }
}

#[tokio::test]
async fn baseline_is_a_no_op_on_prisma_databases() {
    let Some(test_db) = TestDb::create().await else { return };

    let mut conn = PgConnection::connect(&test_db.url).await.unwrap();
    sqlx::raw_sql(LEGACY_PRISMA_SCHEMA).execute(&mut conn).await.unwrap();
    sqlx::raw_sql(
        r#"INSERT INTO "Guild" ("id", "updatedAt", "serpApiKey", "sources") VALUES ('g1', NOW(), 'aa:bb:cc', 'serpapi,antcat');
           INSERT INTO "WatchChannel" ("guildId", "channelId", "name") VALUES ('g1', 'c1', 'ants');
           INSERT INTO "Keyword" ("watchChannelId", "value") VALUES (1, 'Formicidae');
           INSERT INTO "Article" ("guildId", "externalId", "source", "title", "link") VALUES ('g1', 'a1', 'serpapi', 'T', 'L');"#,
    )
    .execute(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();

    let db = Db::connect(&test_db.url).await.unwrap();
    let guild = db.get_guild("g1").await.unwrap().unwrap();
    assert_eq!(guild.serp_api_key.as_deref(), Some("aa:bb:cc"));
    // Channels inherit the sources that were configured on their guild.
    let channel = db.get_watch_channel("g1", "c1").await.unwrap().unwrap();
    assert_eq!(channel.source_list(), vec![SourceKind::SerpApi, SourceKind::AntCat]);
    assert_eq!(db.keyword_values(1).await.unwrap(), vec!["Formicidae"]);
    assert!(db.filter_new_articles("g1", vec![article("a1")]).await.unwrap().is_empty());

    test_db.drop(db).await;
}

#[tokio::test]
async fn repositories_work_on_a_fresh_database() {
    let Some(test_db) = TestDb::create().await else { return };
    let db = Db::connect(&test_db.url).await.unwrap();

    // Guild settings
    let guild = db.get_or_create_guild("g1").await.unwrap();
    assert_eq!((guild.cron_schedule.as_str(), guild.language.as_str(), guild.enabled), ("0 4 * * *", "en", true));
    db.set_language("g1", "fr").await.unwrap();
    db.set_cron_schedule("g1", "0 6 * * *").await.unwrap();
    db.set_antcat_cursor("g1", 200).await.unwrap();
    let guild = db.get_or_create_guild("g1").await.unwrap();
    assert_eq!((guild.language.as_str(), guild.cron_schedule.as_str()), ("fr", "0 6 * * *"));
    assert_eq!(guild.antcat_last_ref_id, 200);
    assert!(!db.toggle_enabled("g1").await.unwrap().enabled);
    assert!(db.toggle_enabled("g1").await.unwrap().enabled);

    // Watch channels
    assert!(db.enabled_guilds().await.unwrap().is_empty(), "guilds without channels are not scheduled");
    let channel = db.add_watch_channel("g1", "c1", Some("ants")).await.unwrap().unwrap();
    assert!(db.add_watch_channel("g1", "c1", None).await.unwrap().is_none());
    assert_eq!(db.enabled_guilds().await.unwrap().len(), 1);
    assert!(db.get_watch_channel_by_id("other-guild", channel.id).await.unwrap().is_none());

    // Sources per channel
    assert_eq!(channel.source_list(), vec![SourceKind::SerpApi], "new channels default to SerpApi");
    db.set_channel_sources(channel.id, &[SourceKind::AntCat]).await.unwrap();
    let channel = db.get_watch_channel("g1", "c1").await.unwrap().unwrap();
    assert_eq!(channel.source_list(), vec![SourceKind::AntCat]);

    // Keywords and pagination
    for i in 1..=30 {
        assert!(db.add_keyword(channel.id, &format!("kw{i}")).await.unwrap());
    }
    assert!(!db.add_keyword(channel.id, "kw1").await.unwrap());
    let page = db.keyword_page(channel.id, 99).await.unwrap();
    assert_eq!((page.page, page.total_pages, page.first_position()), (2, 2, 26));
    assert_eq!(page.keywords, vec!["kw26", "kw27", "kw28", "kw29", "kw30"]);
    assert!(db.remove_keyword_at(channel.id, 2).await.unwrap());
    assert!(!db.remove_keyword_at(channel.id, 99).await.unwrap());
    assert_eq!(&db.keyword_values(channel.id).await.unwrap()[..2], ["kw1", "kw3"]);

    let summaries = db.watch_channel_summaries("g1").await.unwrap();
    assert_eq!((summaries[0].name.as_deref(), summaries[0].keyword_count), (Some("ants"), 29));
    assert_eq!(summaries[0].source_list(), vec![SourceKind::AntCat]);

    // Deduplication
    let fresh = db.filter_new_articles("g1", vec![article("a1"), article("a2"), article("a1")]).await.unwrap();
    assert_eq!(fresh.len(), 2);
    db.mark_notified("g1", &fresh).await.unwrap();
    let fresh = db.filter_new_articles("g1", vec![article("a1"), article("a3")]).await.unwrap();
    assert_eq!(fresh, vec![article("a3")]);

    // Removing a channel cascades to its keywords
    assert!(db.remove_watch_channel("g1", "c1").await.unwrap());
    assert!(db.keyword_values(channel.id).await.unwrap().is_empty());
    db.disable_guild("g1").await.unwrap();
    assert!(!db.get_guild("g1").await.unwrap().unwrap().enabled);

    test_db.drop(db).await;
}

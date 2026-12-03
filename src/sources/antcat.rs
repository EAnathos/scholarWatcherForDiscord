//! AntCat (antcat.org), the ant taxonomy reference catalog. Not keyword-based:
//! each guild keeps a cursor on the last reference ID it has seen.

use anyhow::Result;
use reqwest::Client;
use serde::Deserialize;

use super::Source;
use crate::db::{Db, Guild, NewArticle};
use crate::http;

const SOURCE: &str = "antcat";
const DEFAULT_BASE_URL: &str = "https://antcat.org";
const MAX_ARTICLES_PER_RUN: usize = 10;

/// One entry of `/v1/references`: an object keyed by the reference type.
/// Other types (nested, unknown…) are ignored.
#[derive(Debug, Deserialize)]
struct Entry {
    article_reference: Option<Reference>,
    book_reference: Option<Reference>,
}

#[derive(Debug, Deserialize)]
struct Reference {
    id: i32,
    year: Option<i32>,
    title: Option<String>,
    author_names_string_cache: Option<String>,
    doi: Option<String>,
}

pub struct AntCat {
    http: Client,
    db: Db,
    base_url: String,
}

impl AntCat {
    pub fn new(http: Client, db: Db) -> Self {
        Self { http, db, base_url: DEFAULT_BASE_URL.to_owned() }
    }
}

impl Source for AntCat {
    async fn search(&self, guild: &Guild, _keywords: &[String]) -> Result<Vec<NewArticle>> {
        // Re-read the cursor: it may have moved since `guild` was loaded
        // (one search runs per watch channel).
        let Some(guild) = self.db.get_guild(&guild.id).await? else {
            return Ok(Vec::new());
        };
        let last_ref_id = guild.antcat_last_ref_id;
        tracing::info!(guild_id = %guild.id, last_ref_id, "Searching AntCat from cursor");

        let url = format!("{}/v1/references?starts_at={last_ref_id}", self.base_url);
        let Some(entries) = http::get_json::<Vec<Entry>>(&self.http, &url, SOURCE).await else {
            return Ok(Vec::new());
        };

        let (mut articles, max_id) = collect_new(entries, last_ref_id);
        if max_id > last_ref_id {
            self.db.set_antcat_cursor(&guild.id, max_id).await?;
            tracing::info!(guild_id = %guild.id, old_id = last_ref_id, new_id = max_id, "AntCat cursor updated");
        }
        articles.truncate(MAX_ARTICLES_PER_RUN);
        Ok(articles)
    }
}

/// Articles newer than `last_ref_id`, and the highest reference ID seen.
fn collect_new(entries: Vec<Entry>, last_ref_id: i32) -> (Vec<NewArticle>, i32) {
    let references: Vec<Reference> =
        entries.into_iter().filter_map(|e| e.book_reference.or(e.article_reference)).collect();
    let max_id = references.iter().map(|r| r.id).fold(last_ref_id, i32::max);

    let articles = references
        .into_iter()
        .filter(|r| r.id > last_ref_id)
        .map(|r| {
            let link = match &r.doi {
                Some(doi) => format!("https://doi.org/{doi}"),
                None => format!("https://antcat.org/references/{}", r.id),
            };
            NewArticle {
                external_id: format!("antcat/{}", r.id),
                source: SOURCE,
                title: r.title.unwrap_or_else(|| "Untitled".to_owned()),
                authors: r.author_names_string_cache,
                year: r.year,
                link,
                doi: r.doi,
            }
        })
        .collect();

    (articles, max_id)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn entries(value: serde_json::Value) -> Vec<Entry> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn keeps_references_after_cursor() {
        let data = entries(json!([
            { "article_reference": {
                "id": 101, "year": 2026, "title": "New ant species",
                "author_names_string_cache": "Smith, J.", "doi": "10.1234/test",
                "created_at": "2026-07-01T00:00:00.000Z"
            }},
            { "book_reference": {
                "id": 100, "year": 2025, "title": "Already seen reference",
                "author_names_string_cache": "Old, A.", "doi": null
            }},
            { "nested_reference": { "id": 150 } }
        ]));

        let (articles, max_id) = collect_new(data, 100);
        assert_eq!(max_id, 101);
        assert_eq!(
            articles,
            vec![NewArticle {
                external_id: "antcat/101".into(),
                source: "antcat",
                title: "New ant species".into(),
                authors: Some("Smith, J.".into()),
                year: Some(2026),
                link: "https://doi.org/10.1234/test".into(),
                doi: Some("10.1234/test".into()),
            }]
        );
    }

    #[test]
    fn links_to_antcat_without_doi() {
        let data = entries(json!([{ "article_reference": {
            "id": 51, "year": 2026, "title": "No DOI paper", "author_names_string_cache": "Author, X.", "doi": null
        }}]));

        let (articles, max_id) = collect_new(data, 50);
        assert_eq!(max_id, 51);
        assert_eq!(articles[0].link, "https://antcat.org/references/51");
    }

    #[test]
    fn keeps_cursor_when_nothing_is_new() {
        let (articles, max_id) = collect_new(Vec::new(), 42);
        assert!(articles.is_empty());
        assert_eq!(max_id, 42);
    }
}

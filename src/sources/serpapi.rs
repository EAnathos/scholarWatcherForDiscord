//! Google Scholar through SerpApi. Each guild brings its own API key.
//! One request per watch channel and run: keywords are joined with `OR` to
//! preserve the quota.

use std::sync::LazyLock;

use anyhow::Result;
use regex::Regex;
use reqwest::{Client, Url};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::Source;
use crate::crypto::Crypto;
use crate::db::{Guild, NewArticle};
use crate::http;

const SOURCE: &str = "serpapi";
const DEFAULT_BASE_URL: &str = "https://serpapi.com";

static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(19|20)\d{2}\b").unwrap());

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    organic_results: Vec<OrganicResult>,
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OrganicResult {
    title: Option<String>,
    link: Option<String>,
    result_id: Option<String>,
    publication_info: Option<PublicationInfo>,
}

#[derive(Debug, Deserialize)]
struct PublicationInfo {
    summary: Option<String>,
    authors: Option<Vec<Author>>,
}

#[derive(Debug, Deserialize)]
struct Author {
    name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SerpApiAccount {
    pub plan_name: Option<String>,
    pub total_searches_left: Option<i64>,
    pub this_month_usage: Option<i64>,
}

pub struct SerpApi {
    http: Client,
    crypto: Crypto,
    base_url: String,
}

impl SerpApi {
    pub fn new(http: Client, crypto: Crypto) -> Self {
        Self::with_base_url(http, crypto, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(http: Client, crypto: Crypto, base_url: &str) -> Self {
        Self { http, crypto, base_url: base_url.trim_end_matches('/').to_owned() }
    }

    /// Decrypted API key of the guild, if one is configured.
    pub fn api_key(&self, guild: &Guild) -> Result<Option<String>> {
        guild.serp_api_key.as_deref().map(|k| self.crypto.decrypt(k)).transpose()
    }

    /// Account details; also used to validate a key before saving it.
    pub async fn account(&self, api_key: &str) -> Option<SerpApiAccount> {
        let url = self.url("account.json", &[("api_key", api_key)]);
        http::get_json(&self.http, url.as_str(), SOURCE).await
    }

    fn url(&self, path: &str, params: &[(&str, &str)]) -> Url {
        Url::parse_with_params(&format!("{}/{path}", self.base_url), params).expect("valid SerpApi URL")
    }
}

impl Source for SerpApi {
    async fn search(&self, guild: &Guild, keywords: &[String]) -> Result<Vec<NewArticle>> {
        if keywords.is_empty() {
            return Ok(Vec::new());
        }
        let Some(api_key) = self.api_key(guild)? else {
            tracing::warn!(guild_id = %guild.id, "No SerpApi key configured");
            return Ok(Vec::new());
        };

        let query = keywords.join(" OR ");
        let url = self.url(
            "search.json",
            &[("engine", "google_scholar"), ("q", &query), ("api_key", &api_key), ("scisbd", "1"), ("num", "10")],
        );
        let Some(response) = http::get_json::<SearchResponse>(&self.http, url.as_str(), SOURCE).await else {
            return Ok(Vec::new());
        };
        if let Some(error) = response.error {
            tracing::error!(guild_id = %guild.id, error, "SerpApi error");
            return Ok(Vec::new());
        }

        Ok(response.organic_results.into_iter().filter_map(to_article).collect())
    }
}

fn to_article(result: OrganicResult) -> Option<NewArticle> {
    let link = result.link.filter(|l| !l.is_empty())?;
    let title = result.title.unwrap_or_else(|| "Untitled".to_owned());
    let external_id = result.result_id.unwrap_or_else(|| fallback_id(&title, &link));

    let info = result.publication_info;
    let authors = info
        .as_ref()
        .and_then(|i| i.authors.as_ref())
        .map(|authors| authors.iter().filter_map(|a| a.name.as_deref()).collect::<Vec<_>>().join(", "));
    let year = info
        .as_ref()
        .and_then(|i| i.summary.as_deref())
        .and_then(|s| YEAR.find(s))
        .and_then(|m| m.as_str().parse().ok());

    Some(NewArticle { external_id, source: SOURCE, title, authors, year, link, doi: None })
}

/// Deterministic ID for results without `result_id`.
fn fallback_id(title: &str, link: &str) -> String {
    let digest = hex::encode(Sha256::digest(format!("{title}|{link}")));
    format!("scholar/{}", &digest[..16])
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    const KEY: [u8; 32] = [7; 32];

    fn guild(crypto: &Crypto, api_key: Option<&str>) -> Guild {
        Guild {
            id: "guild1".into(),
            cron_schedule: "0 4 * * *".into(),
            language: "en".into(),
            enabled: true,
            sources: "serpapi".into(),
            antcat_last_ref_id: 0,
            serp_api_key: api_key.map(|k| crypto.encrypt(k).unwrap()),
        }
    }

    async fn setup(body: serde_json::Value) -> (MockServer, SerpApi, Crypto) {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search.json"))
            .and(query_param("api_key", "fake-key"))
            .and(query_param("q", "ants OR bees"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        let crypto = Crypto::new(&KEY);
        let source = SerpApi::with_base_url(Client::new(), crypto.clone(), &server.uri());
        (server, source, crypto)
    }

    fn keywords() -> Vec<String> {
        vec!["ants".into(), "bees".into()]
    }

    #[tokio::test]
    async fn maps_results() {
        let (_server, source, crypto) = setup(json!({
            "organic_results": [{
                "title": "Test Article",
                "link": "https://example.com/article",
                "result_id": "abc123",
                "publication_info": {
                    "summary": "Journal of Testing, 2024",
                    "authors": [{ "name": "John Doe" }, { "name": "Jane Smith" }]
                }
            }, {
                "title": "No link"
            }]
        }))
        .await;

        let articles = source.search(&guild(&crypto, Some("fake-key")), &keywords()).await.unwrap();
        assert_eq!(
            articles,
            vec![NewArticle {
                external_id: "abc123".into(),
                source: "serpapi",
                title: "Test Article".into(),
                authors: Some("John Doe, Jane Smith".into()),
                year: Some(2024),
                link: "https://example.com/article".into(),
                doi: None,
            }]
        );
    }

    #[tokio::test]
    async fn hashes_missing_result_id_like_the_node_version() {
        let (_server, source, crypto) =
            setup(json!({ "organic_results": [{ "title": "No ID Article", "link": "https://example.com/no-id" }] }))
                .await;

        let articles = source.search(&guild(&crypto, Some("fake-key")), &keywords()).await.unwrap();
        assert_eq!(articles[0].external_id, "scholar/7a45757dae1bbd49");
    }

    #[tokio::test]
    async fn returns_nothing_on_api_error() {
        let (_server, source, crypto) = setup(json!({ "error": "Invalid API key" })).await;
        let articles = source.search(&guild(&crypto, Some("fake-key")), &keywords()).await.unwrap();
        assert!(articles.is_empty());
    }

    #[tokio::test]
    async fn skips_request_without_key_or_keywords() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(200)).expect(0).mount(&server).await;
        let crypto = Crypto::new(&KEY);
        let source = SerpApi::with_base_url(Client::new(), crypto.clone(), &server.uri());

        assert!(source.search(&guild(&crypto, None), &keywords()).await.unwrap().is_empty());
        assert!(source.search(&guild(&crypto, Some("fake-key")), &[]).await.unwrap().is_empty());
    }
}

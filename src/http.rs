//! JSON GET with exponential backoff on network errors and retryable statuses.

use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::de::DeserializeOwned;

const MAX_RETRIES: u32 = 3;
const BASE_DELAY: Duration = Duration::from_secs(1);

fn is_retryable(status: StatusCode) -> bool {
    matches!(status.as_u16(), 429 | 500 | 502 | 503 | 504)
}

/// Fetches and decodes `url`, returning `None` once retries are exhausted.
/// `source` only labels log lines; the URL itself is never logged since it may
/// carry an API key.
pub async fn get_json<T: DeserializeOwned>(client: &Client, url: &str, source: &str) -> Option<T> {
    let mut attempt = 1;
    loop {
        let error = match client.get(url).header("Accept", "application/json").send().await {
            Ok(response) if response.status().is_success() => {
                return match response.json().await {
                    Ok(body) => Some(body),
                    Err(error) => {
                        tracing::error!(source, error = %error.without_url(), "Invalid JSON response");
                        None
                    }
                };
            }
            Ok(response) if is_retryable(response.status()) => format!("HTTP {}", response.status()),
            Ok(response) => {
                tracing::error!(source, status = %response.status(), "HTTP error");
                return None;
            }
            Err(error) => error.without_url().to_string(),
        };

        if attempt > MAX_RETRIES {
            tracing::error!(source, error, "Request failed after retries");
            return None;
        }
        let delay = BASE_DELAY * 2u32.pow(attempt - 1);
        tracing::warn!(source, attempt, delay_ms = delay.as_millis() as u64, error, "Retrying request");
        tokio::time::sleep(delay).await;
        attempt += 1;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn retries_retryable_statuses() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(503)).up_to_n_times(2).mount(&server).await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true })))
            .mount(&server)
            .await;

        let body: Option<Value> = get_json(&Client::new(), &server.uri(), "test").await;
        assert_eq!(body, Some(json!({ "ok": true })));
    }

    #[tokio::test]
    async fn gives_up_on_client_errors() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(404)).expect(1).mount(&server).await;

        let body: Option<Value> = get_json(&Client::new(), &server.uri(), "test").await;
        assert_eq!(body, None);
    }
}

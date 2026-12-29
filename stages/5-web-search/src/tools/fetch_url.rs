use std::time::Duration;

use serde::Deserialize;

use super::tavily::Tavily;

pub struct FetchUrl {
    tavily: Tavily,
}

#[derive(Deserialize)]
pub(super) struct FetchArgs {
    pub url: String,
    pub max_chars: Option<u32>,
}

#[derive(Deserialize)]
struct ExtractResponse {
    results: Vec<ExtractHit>,
    #[serde(default)]
    failed_results: Vec<FailedExtract>,
}

#[derive(Deserialize)]
struct ExtractHit {
    raw_content: String,
}

#[derive(Deserialize)]
struct FailedExtract {
    error: String,
}

impl FetchUrl {
    pub fn new(tavily: Tavily) -> Self {
        Self { tavily }
    }

    pub fn definition() -> serde_json::Value {
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "fetch_url",
                "description": "Fetch the readable text of a web page by URL. Use after web_search when snippets aren't enough.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "url": { "type": "string", "description": "The http(s) URL to fetch" },
                        "max_chars": { "type": "integer", "description": "Max characters to return (default 8000)" }
                    },
                    "required": ["url"]
                }
            }
        })
    }

    pub async fn call(&self, args: FetchArgs) -> Result<String, String> {
        let url = args.url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err("url must start with http:// or https://".into());
        }

        let max_chars = args.max_chars.unwrap_or(8000).clamp(500, 20_000) as usize;

        let response = self
            .tavily
            .post(
                "extract",
                serde_json::json!({
                    "urls": url,
                    "extract_depth": "basic",
                    "format": "markdown",
                }),
                Duration::from_secs(15),
                "fetch_url",
            )
            .await?;

        let parsed: ExtractResponse = response
            .json()
            .await
            .map_err(|e| format!("fetch_url parse error: {e}"))?;

        let Some(hit) = parsed.results.into_iter().next() else {
            let reason = parsed
                .failed_results
                .into_iter()
                .next()
                .map(|f| f.error)
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "extract returned no results".into());
            return Err(reason);
        };

        Ok(truncate_chars(&hit.raw_content, max_chars))
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let total = text.chars().count();
    if total <= max_chars {
        return text.to_string();
    }
    let kept: String = text.chars().take(max_chars).collect();
    format!("{kept}\n[truncated: {} more chars]", total - max_chars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Endpoint;
    use fake_llm::{FakeLlmServer, ScriptedResponse};

    fn fetch_at(base_url: String, api_key: &str) -> FetchUrl {
        FetchUrl::new(
            Tavily::from_endpoint(
                reqwest::Client::new(),
                &Endpoint {
                    base_url: Some(base_url),
                    api_key: Some(api_key.into()),
                    model: None,
                },
            )
            .expect("api_key present"),
        )
    }

    #[tokio::test]
    async fn fetch_url_posts_bearer_truncates_content() {
        let long = format!("{}END", "y".repeat(9000));
        let server = FakeLlmServer::spawn(vec![ScriptedResponse::Json(serde_json::json!({
            "results": [{ "url": "https://example.com/page", "raw_content": long }],
            "failed_results": []
        }))])
        .await;

        let base = server.base_url().trim_end_matches("/v1").to_string();
        let result = fetch_at(base, "tvly-extract")
            .call(FetchArgs {
                url: "https://example.com/page".into(),
                max_chars: None,
            })
            .await
            .unwrap();

        let recorded = server.recorded().await;
        assert_eq!(
            recorded[0].authorization.as_deref(),
            Some("Bearer tvly-extract")
        );
        assert_eq!(recorded[0].body["urls"], "https://example.com/page");
        assert_eq!(recorded[0].body["extract_depth"], "basic");
        assert_eq!(recorded[0].body["format"], "markdown");

        assert!(result.ends_with("\n[truncated: 1003 more chars]"), "{result}");
        assert!(!result.contains("END"));
        assert_eq!(
            result.chars().count(),
            8000 + "\n[truncated: 1003 more chars]".chars().count()
        );
    }

    #[tokio::test]
    async fn fetch_url_empty_results_returns_failed_error() {
        let server = FakeLlmServer::spawn(vec![ScriptedResponse::Json(serde_json::json!({
            "results": [],
            "failed_results": [{ "url": "https://example.com", "error": "timeout while fetching" }]
        }))])
        .await;

        let base = server.base_url().trim_end_matches("/v1").to_string();
        let err = fetch_at(base, "tvly-test")
            .call(FetchArgs {
                url: "https://example.com".into(),
                max_chars: Some(1000),
            })
            .await
            .unwrap_err();
        assert!(err.contains("timeout while fetching"), "{err}");
    }

    #[tokio::test]
    async fn fetch_url_rejects_non_http_without_request() {
        let server = FakeLlmServer::spawn(vec![]).await;
        let base = server.base_url().trim_end_matches("/v1").to_string();
        let err = fetch_at(base, "tvly-test")
            .call(FetchArgs {
                url: "file:///etc/passwd".into(),
                max_chars: None,
            })
            .await
            .unwrap_err();
        assert!(err.contains("http://") || err.contains("https://"), "{err}");
        assert!(server.recorded().await.is_empty());
    }
}

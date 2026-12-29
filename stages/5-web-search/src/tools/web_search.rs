use std::time::Duration;

use serde::Deserialize;

use crate::config::Endpoint;

pub struct WebSearch {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
}

#[derive(Deserialize)]
pub(super) struct SearchArgs {
    pub query: String,
    pub max_results: Option<u8>,
}

#[derive(Deserialize)]
struct SearchResponse {
    results: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct SearchHit {
    title: String,
    url: String,
    content: String,
}

impl WebSearch {
    /// Returns `None` when the API key is missing or empty.
    pub fn from_endpoint(client: reqwest::Client, search: &Endpoint) -> Option<Self> {
        let api_key = search.api_key.as_ref().filter(|k| !k.is_empty())?.clone();
        let base_url = search
            .base_url
            .as_deref()
            .filter(|u| !u.is_empty())
            .unwrap_or("https://api.tavily.com")
            .trim_end_matches('/')
            .to_string();
        Some(Self {
            client,
            base_url,
            api_key,
        })
    }

    pub fn definition() -> serde_json::Value {
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "web_search",
                "description": "Search the web for current information on a topic.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "The search query" },
                        "max_results": { "type": "integer", "description": "Number of results (1-5, default 5)" }
                    },
                    "required": ["query"]
                }
            }
        })
    }

    pub async fn call(&self, args: SearchArgs) -> Result<String, String> {
        if args.query.is_empty() {
            return Err("query is required".to_string());
        }
        let max_results = args.max_results.unwrap_or(5).clamp(1, 5);

        let response = self
            .client
            .post(format!("{}/search", self.base_url))
            .bearer_auth(&self.api_key)
            .timeout(Duration::from_secs(10))
            .json(&serde_json::json!({ "query": args.query, "max_results": max_results }))
            .send()
            .await
            .map_err(|e| format!("web_search request failed: {e}"))?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(format!("web_search HTTP {status}: {text}"));
        }

        let parsed: SearchResponse = response
            .json()
            .await
            .map_err(|e| format!("web_search parse error: {e}"))?;

        let out: Vec<_> = parsed
            .results
            .into_iter()
            .map(|r| {
                let snippet: String = r.content.chars().take(300).collect();
                serde_json::json!({ "title": r.title, "url": r.url, "snippet": snippet })
            })
            .collect();
        serde_json::to_string(&out).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fake_llm::{FakeLlmServer, ScriptedResponse};

    fn search_at(base_url: String, api_key: &str) -> WebSearch {
        WebSearch::from_endpoint(
            reqwest::Client::new(),
            &Endpoint {
                base_url: Some(base_url),
                api_key: Some(api_key.into()),
                model: None,
            },
        )
        .expect("api_key present")
    }

    #[tokio::test]
    async fn web_search_posts_bearer_truncates_snippet() {
        let long = format!("{}END", "x".repeat(350));
        let server = FakeLlmServer::spawn(vec![ScriptedResponse::Json(serde_json::json!({
            "results": [{ "title": "Example", "url": "https://example.com", "content": long }]
        }))])
        .await;

        let base = server.base_url().trim_end_matches("/v1").to_string();
        let result = search_at(base, "tvly-test")
            .call(SearchArgs {
                query: "rust async".into(),
                max_results: Some(3),
            })
            .await
            .unwrap();

        let recorded = server.recorded().await;
        assert_eq!(
            recorded[0].authorization.as_deref(),
            Some("Bearer tvly-test")
        );
        assert_eq!(recorded[0].body["query"], "rust async");
        assert_eq!(recorded[0].body["max_results"], 3);

        let hit = &serde_json::from_str::<serde_json::Value>(&result).unwrap()[0];
        assert_eq!(hit["title"], "Example");
        assert_eq!(hit["url"], "https://example.com");
        let snippet = hit["snippet"].as_str().unwrap();
        assert_eq!(snippet.chars().count(), 300);
        assert!(!snippet.contains("END"));
    }

    #[tokio::test]
    async fn web_search_non_2xx_returns_err() {
        let server = FakeLlmServer::spawn(vec![ScriptedResponse::HttpStatus {
            status: 401,
            body: "nope".into(),
        }])
        .await;
        let base = server.base_url().trim_end_matches("/v1").to_string();
        let err = search_at(base, "bad-key")
            .call(SearchArgs {
                query: "x".into(),
                max_results: None,
            })
            .await
            .unwrap_err();
        assert!(err.contains("401"), "{err}");
    }
}

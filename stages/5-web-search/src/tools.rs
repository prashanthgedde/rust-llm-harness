use std::time::Duration;

use serde::Deserialize;

use crate::config::Endpoint;
use crate::datetime;

/// Tool definitions + dispatch. `search` is set only when an API key is configured.
pub struct Tools {
    client: reqwest::Client,
    timezone: String,
    search: Option<(String /* base_url */, String /* api_key */)>,
}

impl Tools {
    pub fn new(client: reqwest::Client, timezone: String, search: &Endpoint) -> Self {
        let search = search
            .api_key
            .as_ref()
            .filter(|k| !k.is_empty())
            .map(|key| {
                let base = search
                    .base_url
                    .as_deref()
                    .filter(|u| !u.is_empty())
                    .unwrap_or("https://api.tavily.com")
                    .trim_end_matches('/')
                    .to_string();
                (base, key.clone())
            });
        Self { client, timezone, search }
    }

    /// OpenAI-format tool list. Includes `web_search` only when search is configured.
    pub fn definitions(&self) -> serde_json::Value {
        let mut tools = vec![serde_json::json!({
            "type": "function",
            "function": {
                "name": "get_current_time",
                "description": "Get the current date and time in an IANA timezone (e.g. 'Asia/Kolkata', 'America/New_York'). Omit the timezone to use the configured default.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "timezone": { "type": "string", "description": "IANA timezone name, e.g. 'Asia/Kolkata'" }
                    },
                    "required": []
                }
            }
        })];
        if self.search.is_some() {
            tools.push(serde_json::json!({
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
            }));
        }
        serde_json::Value::Array(tools)
    }

    /// Execute a tool by name with its JSON arguments, returning the result text.
    pub async fn dispatch(&self, name: &str, arguments: &str) -> Result<String, String> {
        match name {
            "get_current_time" => {
                let args: serde_json::Value =
                    serde_json::from_str(arguments).map_err(|e| format!("invalid arguments: {e}"))?;
                let zone = args["timezone"]
                    .as_str()
                    .filter(|z| !z.is_empty())
                    .unwrap_or(&self.timezone);
                Ok(datetime::now_in_zone(zone))
            }
            "web_search" => self.web_search(arguments).await,
            other => Err(format!("unknown tool: {other}")),
        }
    }

    async fn web_search(&self, arguments: &str) -> Result<String, String> {
        let (base_url, api_key) = self
            .search
            .as_ref()
            .ok_or_else(|| "web_search is not configured".to_string())?;
        let args: serde_json::Value =
            serde_json::from_str(arguments).map_err(|e| format!("invalid arguments: {e}"))?;
        let query = args["query"]
            .as_str()
            .filter(|q| !q.is_empty())
            .ok_or_else(|| "query is required".to_string())?;
        let max_results = args["max_results"].as_u64().unwrap_or(5).clamp(1, 5);

        let response = self
            .client
            .post(format!("{base_url}/search"))
            .bearer_auth(api_key)
            .timeout(Duration::from_secs(10))
            .json(&serde_json::json!({ "query": query, "max_results": max_results }))
            .send()
            .await
            .map_err(|e| format!("web_search request failed: {e}"))?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(format!("web_search HTTP {status}: {text}"));
        }

        #[derive(Deserialize)]
        struct SearchResponse { results: Vec<SearchHit> }
        #[derive(Deserialize)]
        struct SearchHit { title: String, url: String, content: String }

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

    fn tools_with_search(base_url: Option<String>, api_key: Option<&str>) -> Tools {
        Tools::new(
            reqwest::Client::new(),
            "UTC".into(),
            &Endpoint { base_url, api_key: api_key.map(str::to_string), model: None },
        )
    }

    fn tool_names(tools: &Tools) -> Vec<String> {
        tools
            .definitions()
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn definitions_omit_web_search_when_unconfigured() {
        assert_eq!(tool_names(&tools_with_search(None, None)), ["get_current_time"]);
    }

    #[test]
    fn definitions_include_web_search_when_configured() {
        assert_eq!(
            tool_names(&tools_with_search(None, Some("tvly-test"))),
            ["get_current_time", "web_search"]
        );
    }

    #[tokio::test]
    async fn web_search_posts_bearer_truncates_snippet() {
        let long = format!("{}END", "x".repeat(350));
        let server = FakeLlmServer::spawn(vec![ScriptedResponse::Json(serde_json::json!({
            "results": [{ "title": "Example", "url": "https://example.com", "content": long }]
        }))])
        .await;

        let base = server.base_url().trim_end_matches("/v1").to_string();
        let result = tools_with_search(Some(base), Some("tvly-test"))
            .dispatch("web_search", r#"{"query":"rust async","max_results":3}"#)
            .await
            .unwrap();

        let recorded = server.recorded().await;
        assert_eq!(recorded[0].authorization.as_deref(), Some("Bearer tvly-test"));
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
        let err = tools_with_search(Some(base), Some("bad-key"))
            .dispatch("web_search", r#"{"query":"x"}"#)
            .await
            .unwrap_err();
        assert!(err.contains("401"), "{err}");
    }
}

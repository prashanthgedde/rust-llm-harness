use std::time::Duration;

use crate::config::Endpoint;

/// Shared Tavily HTTP client (bearer auth + base URL).
#[derive(Clone)]
pub struct Tavily {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
}

impl Tavily {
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

    /// POST `{base}/{path}` with bearer auth; errors on transport failure or non-2xx.
    pub async fn post(
        &self,
        path: &str,
        body: serde_json::Value,
        timeout: Duration,
        tool: &str,
    ) -> Result<reqwest::Response, String> {
        let response = self
            .client
            .post(format!("{}/{path}", self.base_url))
            .bearer_auth(&self.api_key)
            .timeout(timeout)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("{tool} request failed: {e}"))?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(format!("{tool} HTTP {status}: {text}"));
        }
        Ok(response)
    }
}

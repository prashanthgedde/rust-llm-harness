use std::time::Duration;

use crate::config::Config;
use crate::prompt;

/// A reusable connection to an OpenAI-compatible chat-completions endpoint.
///
/// Holds the shared HTTP client and the endpoint/model/auth settings resolved
/// from [`Config`].
pub struct Llm {
    client: reqwest::Client,
    url: String,
    model: String,
    api_key: Option<String>,
}

impl Llm {
    /// Build an `Llm` from the parsed configuration.
    pub fn new(config: &Config) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(300))
            .build()?;

        let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));

        Ok(Self {
            client,
            url,
            model: config.model.clone(),
            api_key: config.api_key.clone(),
        })
    }

    /// Send a single prompt to the LLM and return the assistant's reply text.
    pub async fn send(&self, prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
        let body = prompt::chat_request_body(&self.model, prompt);

        let mut request = self.client.post(&self.url).json(&body);
        if let Some(api_key) = &self.api_key {
            request = request.bearer_auth(api_key);
        }

        let response = request.send().await?;
        let status = response.status();
        let text = response.text().await?;

        if !status.is_success() {
            return Err(format!("HTTP {status}: {text}").into());
        }

        let json: serde_json::Value = serde_json::from_str(&text)?;
        let reply = json["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("unexpected response format")?;

        Ok(reply.to_string())
    }
}

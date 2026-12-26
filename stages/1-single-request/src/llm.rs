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

        Ok(Self {
            client,
            url: chat_completions_url(&config.base_url),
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
            return Err(http_error_message(status, &text).into());
        }

        let json: serde_json::Value = serde_json::from_str(&text)?;
        Ok(parse_assistant_reply(&json)?)
    }
}

/// Build the chat-completions URL from a base URL, normalizing a trailing slash.
fn chat_completions_url(base_url: &str) -> String {
    format!("{}/chat/completions", base_url.trim_end_matches('/'))
}

/// Format a non-2xx HTTP response into the error string returned by [`Llm::send`].
fn http_error_message(status: reqwest::StatusCode, body: &str) -> String {
    format!("HTTP {status}: {body}")
}

/// Extract the assistant message content from a chat-completions JSON body.
fn parse_assistant_reply(json: &serde_json::Value) -> Result<String, &'static str> {
    json["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_string)
        .ok_or("unexpected response format")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use fake_llm::{FakeLlmServer, ScriptedResponse};
    use reqwest::StatusCode;

    #[test]
    fn chat_completions_url_strips_trailing_slash() {
        assert_eq!(
            chat_completions_url("http://localhost:11434/v1/"),
            "http://localhost:11434/v1/chat/completions"
        );
    }

    #[test]
    fn chat_completions_url_without_trailing_slash() {
        assert_eq!(
            chat_completions_url("http://localhost:11434/v1"),
            "http://localhost:11434/v1/chat/completions"
        );
    }

    #[test]
    fn parse_assistant_reply_reads_content() {
        let json = serde_json::json!({
            "choices": [{ "message": { "role": "assistant", "content": "Paris" } }]
        });
        assert_eq!(parse_assistant_reply(&json).unwrap(), "Paris");
    }

    #[test]
    fn parse_assistant_reply_rejects_empty_choices() {
        let json = serde_json::json!({ "choices": [] });
        assert_eq!(
            parse_assistant_reply(&json).unwrap_err(),
            "unexpected response format"
        );
    }

    #[test]
    fn parse_assistant_reply_rejects_missing_content() {
        let json = serde_json::json!({
            "choices": [{ "message": { "role": "assistant" } }]
        });
        assert_eq!(
            parse_assistant_reply(&json).unwrap_err(),
            "unexpected response format"
        );
    }

    #[test]
    fn parse_assistant_reply_rejects_null_content() {
        let json = serde_json::json!({
            "choices": [{ "message": { "role": "assistant", "content": null } }]
        });
        assert_eq!(
            parse_assistant_reply(&json).unwrap_err(),
            "unexpected response format"
        );
    }

    #[test]
    fn http_error_message_includes_status_and_body() {
        let msg = http_error_message(StatusCode::BAD_REQUEST, "{\"error\":\"bad request\"}");
        assert_eq!(msg, "HTTP 400 Bad Request: {\"error\":\"bad request\"}");
    }

    #[tokio::test]
    async fn send_round_trip_returns_reply_and_sends_bearer_auth() {
        let server = FakeLlmServer::spawn(vec![ScriptedResponse::Json(serde_json::json!({
            "choices": [{ "message": { "role": "assistant", "content": "Paris" } }]
        }))])
        .await;

        let llm = Llm::new(&Config {
            base_url: server.base_url(),
            model: "test-model".into(),
            api_key: Some("secret-token".into()),
            prompt: "unused".into(),
        })
        .unwrap();

        let reply = llm.send("What is the capital of France?").await.unwrap();
        assert_eq!(reply, "Paris");

        let recorded = server.recorded().await;
        assert_eq!(recorded.len(), 1);
        assert_eq!(
            recorded[0].authorization.as_deref(),
            Some("Bearer secret-token")
        );
        assert_eq!(recorded[0].body["model"], "test-model");
        assert_eq!(
            recorded[0].body["messages"][1]["content"],
            "What is the capital of France?"
        );
    }

    #[tokio::test]
    async fn send_propagates_non_2xx_http_error() {
        let server = FakeLlmServer::spawn(vec![ScriptedResponse::HttpStatus {
            status: 500,
            body: "upstream boom".into(),
        }])
        .await;

        let llm = Llm::new(&Config {
            base_url: server.base_url(),
            model: "test-model".into(),
            api_key: None,
            prompt: "unused".into(),
        })
        .unwrap();

        let err = llm.send("hi").await.unwrap_err().to_string();
        assert!(err.contains("HTTP 500"), "{err}");
        assert!(err.contains("upstream boom"), "{err}");
    }
}

use std::time::{Duration, Instant};

use crate::config::Config;
use crate::prompt;
use crate::tools;

/// A reusable connection to an OpenAI-compatible chat-completions endpoint.
///
/// Holds the shared HTTP client and the endpoint/model/auth settings resolved
/// from [`Config`], so multiple prompts can be sent without reconfiguring.
///
/// Each [`Llm::send`] call sends the prompt as a fresh, standalone conversation
/// (no prior context is carried over).
pub struct Llm {
    client: reqwest::Client,
    url: String,
    model: String,
    api_key: Option<String>,
    timezone: String,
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
            timezone: config.timezone.clone(),
        })
    }

    /// Send a single prompt to the LLM and return the assistant's reply text.
    ///
    /// Handles the tool-call loop: if the model asks to call a tool, the tool
    /// is executed and its result is fed back until the model answers with text.
    pub async fn send(&self, prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
        let mut body = prompt::chat_request_body(&self.model, prompt);

        // Cap tool-call rounds so a misbehaving model can't loop forever.
        for _round in 0..8 {
            let json = self.post(&body).await?;
            let message = json["choices"][0]["message"].clone();

            let tool_calls = message["tool_calls"].as_array().cloned().unwrap_or_default();
            if tool_calls.is_empty() {
                let reply = message["content"]
                    .as_str()
                    .ok_or("unexpected response format")?;
                return Ok(reply.to_string());
            }

            // Append the assistant's tool-call message, then one tool result per call.
            let messages = body["messages"].as_array_mut().expect("messages is an array");
            messages.push(message);

            for call in &tool_calls {
                let name = call["function"]["name"].as_str().unwrap_or("");
                let arguments = call["function"]["arguments"].as_str().unwrap_or("{}");
                let call_id = call["id"].as_str().unwrap_or("");

                if std::env::var_os("LLM_LOG").is_some() {
                    eprintln!("[llm] tool call: {name}({arguments})");
                }

                let result = tools::dispatch(name, arguments, &self.timezone)
                    .unwrap_or_else(|e| format!("error: {e}"));

                if std::env::var_os("LLM_LOG").is_some() {
                    eprintln!("[llm] tool result: {result}");
                }

                messages.push(serde_json::json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "content": result,
                }));
            }
        }

        Err("too many tool-call rounds".into())
    }

    /// POST the given request body and return the parsed response JSON.
    async fn post(&self, body: &serde_json::Value) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        if std::env::var_os("LLM_LOG").is_some() {
            eprintln!("[llm] request -> {}", self.url);
            eprintln!("[llm] request body: {}", body);
        }

        let mut request = self.client.post(&self.url).json(body);
        if let Some(api_key) = &self.api_key {
            request = request.bearer_auth(api_key);
        }

        let started = Instant::now();
        let response = request.send().await?;
        let status = response.status();
        let text = response.text().await?;
        eprintln!("[llm] request took {:.2?}", started.elapsed());

        if std::env::var_os("LLM_LOG").is_some() {
            eprintln!("[llm] response (HTTP {status}): {text}");
        }

        if !status.is_success() {
            return Err(format!("HTTP {status}: {text}").into());
        }

        Ok(serde_json::from_str(&text)?)
    }
}

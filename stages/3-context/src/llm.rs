use std::time::{Duration, Instant};

use crate::config::Config;
use crate::prompt;
use crate::tools;

/// A reusable connection to an OpenAI-compatible chat-completions endpoint.
///
/// Holds the shared HTTP client, the endpoint/model/auth settings, and the
/// running conversation history so follow-up prompts have context.
pub struct Llm {
    client: reqwest::Client,
    url: String,
    model: String,
    api_key: Option<String>,
    timezone: String,
    history: Vec<serde_json::Value>,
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
            history: vec![prompt::system_message()],
        })
    }

    /// A human-readable summary of the current conversation history.
    ///
    /// Shows each message's role and a character count, plus the total.
    /// Token counts are a rough estimate (chars / 4).
    pub fn context_summary(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("context: {} messages\n", self.history.len()));

        let mut total_chars = 0usize;
        for (i, message) in self.history.iter().enumerate() {
            let role = message["role"].as_str().unwrap_or("?");
            let content = message["content"].as_str().unwrap_or("");
            let text = if !content.is_empty() {
                content.to_string()
            } else if let Some(calls) = message["tool_calls"].as_array() {
                let names: Vec<&str> = calls
                    .iter()
                    .map(|c| c["function"]["name"].as_str().unwrap_or("?"))
                    .collect();
                format!("[tool calls: {}]", names.join(", "))
            } else {
                String::new()
            };
            total_chars += text.chars().count();

            let preview: String = text.chars().take(60).collect();
            let preview = preview.replace('\n', " ");
            out.push_str(&format!(
                "  {i:>2} {role:<9} {:>5} chars  {preview}\n",
                text.chars().count()
            ));
        }

        out.push_str(&format!(
            "total: {total_chars} chars (~{} tokens)\n",
            total_chars / 4
        ));
        out
    }

    /// Send a prompt, continuing the conversation, and return the reply text.
    ///
    /// The new user message and the assistant's final reply are appended to the
    /// history, so later prompts see everything said so far. Tool calls and
    /// their results are kept in the history too.
    pub async fn send(&mut self, prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
        self.history
            .push(serde_json::json!({ "role": "user", "content": prompt }));

        // Cap tool-call rounds so a misbehaving model can't loop forever.
        for _round in 0..8 {
            let body = prompt::chat_request_body(&self.model, &self.history);
            let json = self.post(&body).await?;
            let message = json["choices"][0]["message"].clone();

            let tool_calls = message["tool_calls"].as_array().cloned().unwrap_or_default();
            if tool_calls.is_empty() {
                let reply = message["content"]
                    .as_str()
                    .ok_or("unexpected response format")?
                    .to_string();
                self.history.push(message);
                return Ok(reply);
            }

            // Append the assistant's tool-call message, then one tool result per call.
            self.history.push(message);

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

                self.history.push(serde_json::json!({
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use fake_llm::{FakeLlmServer, ScriptedResponse};

    fn test_config(base_url: String) -> Config {
        Config {
            base_url,
            model: "test-model".into(),
            api_key: None,
            timezone: "UTC".into(),
            prompts: vec![],
        }
    }

    fn assistant_text(content: &str) -> ScriptedResponse {
        ScriptedResponse::Json(serde_json::json!({
            "choices": [{ "message": { "role": "assistant", "content": content } }]
        }))
    }

    #[tokio::test]
    async fn second_send_includes_prior_user_and_assistant_turns() {
        let server = FakeLlmServer::spawn(vec![
            assistant_text("My name is Ada."),
            assistant_text("Your name is Ada."),
        ])
        .await;

        let mut llm = Llm::new(&test_config(server.base_url())).unwrap();
        assert_eq!(llm.send("My name is Ada.").await.unwrap(), "My name is Ada.");
        assert_eq!(
            llm.send("What is my name?").await.unwrap(),
            "Your name is Ada."
        );

        let recorded = server.recorded().await;
        assert_eq!(recorded.len(), 2);

        let messages = recorded[1].body["messages"].as_array().unwrap();
        assert!(messages.iter().any(|m| m["role"] == "system"));
        assert!(
            messages
                .iter()
                .any(|m| m["role"] == "user" && m["content"] == "My name is Ada.")
        );
        assert!(
            messages
                .iter()
                .any(|m| m["role"] == "assistant" && m["content"] == "My name is Ada.")
        );
        assert_eq!(messages.last().unwrap()["content"], "What is my name?");
    }
}

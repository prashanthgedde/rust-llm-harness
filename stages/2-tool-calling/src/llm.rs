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

    fn tool_call(id: &str, name: &str, arguments: &str) -> ScriptedResponse {
        ScriptedResponse::Json(serde_json::json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": id,
                        "type": "function",
                        "function": { "name": name, "arguments": arguments }
                    }]
                }
            }]
        }))
    }

    #[tokio::test]
    async fn tool_loop_sends_tool_role_with_matching_call_id() {
        let server = FakeLlmServer::spawn(vec![
            tool_call("call_time_1", "get_current_time", r#"{"timezone":"UTC"}"#),
            assistant_text("It is noon UTC."),
        ])
        .await;

        let llm = Llm::new(&test_config(server.base_url())).unwrap();
        let reply = llm.send("What time is it in UTC?").await.unwrap();
        assert_eq!(reply, "It is noon UTC.");

        let recorded = server.recorded().await;
        assert_eq!(recorded.len(), 2);

        let messages = recorded[1].body["messages"].as_array().unwrap();
        let tool_msg = messages
            .iter()
            .find(|m| m["role"] == "tool")
            .expect("second request should include a tool result");
        assert_eq!(tool_msg["tool_call_id"], "call_time_1");
        assert!(tool_msg["content"].as_str().unwrap().contains("UTC"));
    }

    #[tokio::test]
    async fn unknown_tool_error_is_fed_back_to_model() {
        let server = FakeLlmServer::spawn(vec![
            tool_call("call_bad", "not_a_real_tool", "{}"),
            assistant_text("I could not use that tool."),
        ])
        .await;

        let llm = Llm::new(&test_config(server.base_url())).unwrap();
        let reply = llm.send("call a missing tool").await.unwrap();
        assert_eq!(reply, "I could not use that tool.");

        let recorded = server.recorded().await;
        assert_eq!(recorded.len(), 2);
        let tool_msg = recorded[1].body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["role"] == "tool")
            .expect("tool result message");
        assert_eq!(tool_msg["tool_call_id"], "call_bad");
        assert!(
            tool_msg["content"]
                .as_str()
                .unwrap()
                .contains("unknown tool: not_a_real_tool"),
            "{}",
            tool_msg["content"]
        );
    }

    #[tokio::test]
    async fn tool_loop_stops_after_eight_rounds() {
        let responses = (0..8)
            .map(|i| tool_call(&format!("call_{i}"), "get_current_time", "{}"))
            .collect();
        let server = FakeLlmServer::spawn(responses).await;

        let llm = Llm::new(&test_config(server.base_url())).unwrap();
        let err = llm.send("loop forever").await.unwrap_err().to_string();
        assert_eq!(err, "too many tool-call rounds");
        assert_eq!(server.recorded().await.len(), 8);
    }
}

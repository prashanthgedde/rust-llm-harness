use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use futures_util::StreamExt;

use crate::config::Config;
use crate::prompt;
use crate::render::{AgentEvent, NullRenderer, Renderer};
use crate::tools::Tools;

/// A reusable connection to an OpenAI-compatible chat-completions endpoint.
///
/// Holds the shared HTTP client, the endpoint/model/auth settings, and the
/// running conversation history so follow-up prompts have context.
pub struct Llm {
    client: reqwest::Client,
    url: String,
    model: String,
    api_key: Option<String>,
    think: bool,
    tools: Tools,
    history: Vec<serde_json::Value>,
}

impl Llm {
    /// Build an `Llm` from the parsed configuration.
    pub fn new(config: &Config) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(300))
            .build()?;

        let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
        let tools = Tools::new(client.clone(), config.timezone.clone(), &config.search);

        Ok(Self {
            client,
            url,
            model: config.model.clone(),
            api_key: config.api_key.clone(),
            think: config.think,
            tools,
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

    /// Send a prompt with a no-op renderer (quiet for tests / non-CLI callers).
    #[allow(dead_code)] // exercised by unit tests; binary uses `send_with_renderer`
    pub async fn send(&mut self, prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
        self.send_with_renderer(prompt, &mut NullRenderer).await
    }

    /// Send a prompt, streaming events through `renderer`.
    ///
    /// Each tool-call round is streamed: text/reasoning deltas and tool
    /// chrome go to the renderer. Tool calls are accumulated from the stream,
    /// executed, and fed back until the model answers with text.
    pub async fn send_with_renderer(
        &mut self,
        prompt: &str,
        renderer: &mut (impl Renderer + ?Sized),
    ) -> Result<String, Box<dyn std::error::Error>> {
        self.history
            .push(serde_json::json!({ "role": "user", "content": prompt }));

        let turn_started = Instant::now();
        let mut rounds = 0usize;
        let mut tool_calls_total = 0usize;

        // Cap tool-call rounds so a misbehaving model can't loop forever.
        for _ in 0..8 {
            rounds += 1;
            let body =
                prompt::chat_request_body(&self.model, &self.history, self.think, &self.tools);
            let (content, tool_calls) = self.stream(&body, renderer).await?;

            if tool_calls.is_empty() {
                self.history.push(serde_json::json!({
                    "role": "assistant",
                    "content": content,
                }));
                renderer.render(AgentEvent::TurnDone {
                    elapsed: turn_started.elapsed(),
                    rounds,
                    tool_calls: tool_calls_total,
                });
                return Ok(content);
            }

            tool_calls_total += tool_calls.len();
            renderer.render(AgentEvent::StepTools {
                step: rounds,
                count: tool_calls.len(),
            });

            // Append the assistant's tool-call message, then one tool result per call.
            self.history.push(serde_json::json!({
                "role": "assistant",
                "content": null,
                "tool_calls": tool_calls,
            }));

            let last_idx = tool_calls.len().saturating_sub(1);
            for (i, call) in tool_calls.iter().enumerate() {
                let name = call["function"]["name"].as_str().unwrap_or("");
                let arguments = call["function"]["arguments"].as_str().unwrap_or("{}");
                let call_id = call["id"].as_str().unwrap_or("");
                let is_last = i == last_idx;

                if std::env::var_os("LLM_LOG").is_some() {
                    eprintln!("[llm] tool call: {name}({arguments})");
                }

                renderer.render(AgentEvent::ToolStart {
                    name: name.to_string(),
                    args: arguments.to_string(),
                    is_last,
                });

                let tool_started = Instant::now();
                let (result, ok) = match self.tools.dispatch(name, arguments).await {
                    Ok(text) => (text, true),
                    Err(e) => (format!("error: {e}"), false),
                };
                let elapsed = tool_started.elapsed();

                if std::env::var_os("LLM_LOG").is_some() {
                    eprintln!("[llm] tool result: {result}");
                }

                renderer.render(AgentEvent::ToolEnd {
                    output: result.clone(),
                    ok,
                    elapsed,
                    is_last,
                });

                self.history.push(serde_json::json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "content": result,
                }));
            }
        }

        Err("too many tool-call rounds".into())
    }

    /// POST a streaming request and collect the reply text and any tool calls.
    ///
    /// Reads server-sent events (`data: {...}` lines), emits content/reasoning
    /// deltas through the renderer, and returns the accumulated content plus
    /// the tool calls (assembled from their streamed fragments).
    async fn stream(
        &self,
        body: &serde_json::Value,
        renderer: &mut (impl Renderer + ?Sized),
    ) -> Result<(String, Vec<serde_json::Value>), Box<dyn std::error::Error>> {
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

        if !status.is_success() {
            let text = response.text().await?;
            return Err(format!("HTTP {status}: {text}").into());
        }

        let mut stream = response.bytes_stream();
        let mut buffer = String::new();
        let mut content = String::new();
        let mut tool_calls: BTreeMap<u64, serde_json::Value> = BTreeMap::new();

        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            buffer.push_str(&String::from_utf8_lossy(&chunk));

            // SSE events are separated by newlines; each `data:` line is JSON.
            while let Some(pos) = buffer.find('\n') {
                let line = buffer[..pos].trim().to_string();
                buffer.drain(..=pos);

                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data.is_empty() || data == "[DONE]" {
                    continue;
                }

                let Ok(event) = serde_json::from_str::<serde_json::Value>(data) else {
                    continue;
                };

                if let Some(delta) = event["choices"].get(0).and_then(|c| c.get("delta")) {
                    if self.think {
                        // Ollama OpenAI-compat: reasoning tokens in delta.reasoning.
                        // Also accept reasoning_content for DeepSeek-style servers.
                        let reasoning = delta["reasoning"]
                            .as_str()
                            .or_else(|| delta["reasoning_content"].as_str());
                        if let Some(text) = reasoning {
                            if !text.is_empty() {
                                renderer.render(AgentEvent::ThinkingDelta(text.to_string()));
                            }
                        }
                    }

                    if let Some(text) = delta["content"].as_str() {
                        if !text.is_empty() {
                            content.push_str(text);
                            renderer.render(AgentEvent::TextDelta(text.to_string()));
                        }
                    }

                    if let Some(calls) = delta["tool_calls"].as_array() {
                        for call in calls {
                            let index = call["index"].as_u64().unwrap_or(0);
                            let entry = tool_calls.entry(index).or_insert_with(|| {
                                serde_json::json!({
                                    "id": "",
                                    "type": "function",
                                    "function": { "name": "", "arguments": "" },
                                })
                            });

                            if let Some(id) = call["id"].as_str() {
                                if !id.is_empty() {
                                    entry["id"] = serde_json::json!(id);
                                }
                            }
                            if let Some(name) = call["function"]["name"].as_str() {
                                if !name.is_empty() {
                                    entry["function"]["name"] = serde_json::json!(name);
                                }
                            }
                            if let Some(args) = call["function"]["arguments"].as_str() {
                                let existing =
                                    entry["function"]["arguments"].as_str().unwrap_or("");
                                entry["function"]["arguments"] =
                                    serde_json::json!(format!("{existing}{args}"));
                            }
                        }
                    }
                }
            }
        }

        if std::env::var_os("LLM_LOG").is_some() {
            eprintln!("[llm] stream done in {:.2?}", started.elapsed());
        }

        Ok((content, tool_calls.into_values().collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use fake_llm::{FakeLlmServer, ScriptedResponse};

    fn test_config(base_url: String, think: bool) -> Config {
        Config {
            base_url,
            model: "test-model".into(),
            api_key: None,
            timezone: "UTC".into(),
            think,
            render: crate::config::RenderMode::Markdown,
            search: crate::config::Endpoint::default(),
            prompts: vec![],
        }
    }

    fn sse_text_reply(content: &str) -> ScriptedResponse {
        let line = format!(
            "data: {{\"choices\":[{{\"delta\":{{\"content\":{}}}}}]}}\n\ndata: [DONE]\n\n",
            serde_json::to_string(content).unwrap()
        );
        ScriptedResponse::SseChunks(vec![line.into_bytes()])
    }

    #[tokio::test]
    async fn sse_handles_data_line_split_across_tcp_chunks() {
        // Split mid-`data:` payload so the client must reassemble across reads.
        let prefix = b"data: {\"choices\":[{\"delta\":{\"content\":\"Hel".to_vec();
        let suffix = b"lo\"}}]}\n\ndata: [DONE]\n\n".to_vec();
        let server =
            FakeLlmServer::spawn(vec![ScriptedResponse::SseChunks(vec![prefix, suffix])]).await;

        let mut llm = Llm::new(&test_config(server.base_url(), false)).unwrap();
        let reply = llm.send("say hello").await.unwrap();
        assert_eq!(reply, "Hello");
    }

    #[tokio::test]
    async fn streamed_tool_call_fragments_are_stitched_by_index() {
        let tool_round = ScriptedResponse::SseChunks(vec![
            b"data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"get_current_time\",\"arguments\":\"\"}}]}}]}\n\n".to_vec(),
            b"data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"timezone\\\":\"}}]}}]}\n\n".to_vec(),
            b"data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"UTC\\\"}\"}}]}}]}\n\ndata: [DONE]\n\n".to_vec(),
        ]);
        let server = FakeLlmServer::spawn(vec![tool_round, sse_text_reply("Time fetched.")]).await;

        let mut llm = Llm::new(&test_config(server.base_url(), false)).unwrap();
        let reply = llm.send("What time is it in UTC?").await.unwrap();
        assert_eq!(reply, "Time fetched.");

        let recorded = server.recorded().await;
        assert_eq!(recorded.len(), 2);
        let tool_msg = recorded[1].body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["role"] == "tool")
            .expect("tool result after stitched call");
        assert_eq!(tool_msg["tool_call_id"], "call_1");
        assert!(tool_msg["content"].as_str().unwrap().contains("UTC"));
    }

    #[tokio::test]
    async fn request_payload_includes_think_false() {
        let server = FakeLlmServer::spawn(vec![sse_text_reply("ok")]).await;
        let mut llm = Llm::new(&test_config(server.base_url(), false)).unwrap();
        let _ = llm.send("hi").await.unwrap();

        let recorded = server.recorded().await;
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].body["think"], false);
        assert_eq!(recorded[0].body["stream"], true);
    }
}

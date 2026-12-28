use crate::tools::Tools;

/// The system prompt sent at the start of the conversation.
pub fn system_prompt() -> String {
    "You are a helpful assistant. You have tools available; use them when they help answer the question.".to_string()
}

/// The system message that starts a conversation.
pub fn system_message() -> serde_json::Value {
    serde_json::json!({ "role": "system", "content": system_prompt() })
}

/// Build the streaming chat-completions request body from the conversation.
///
/// `messages` is the full history (system message first, then prior turns).
/// `think` is passed through as Ollama's `think` flag to allow/deny reasoning.
pub fn chat_request_body(
    model: &str,
    messages: &[serde_json::Value],
    think: bool,
    tools: &Tools,
) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": messages,
        "tools": tools.definitions(),
        "stream": true,
        "think": think,
    })
}

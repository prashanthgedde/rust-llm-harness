use crate::tools;

/// The system prompt sent at the start of the conversation.
pub fn system_prompt() -> String {
    "You are a helpful assistant. You have tools available; use them when they help answer the question.".to_string()
}

/// The system message that starts a conversation.
pub fn system_message() -> serde_json::Value {
    serde_json::json!({ "role": "system", "content": system_prompt() })
}

/// Build the chat-completions request body from the conversation so far.
///
/// `messages` is the full history (system message first, then prior turns),
/// ending with the user's new prompt.
pub fn chat_request_body(model: &str, messages: &[serde_json::Value]) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": messages,
        "tools": tools::definitions(),
    })
}

use crate::tools;

/// The system prompt sent with every request.
pub fn system_prompt() -> String {
    "You are a helpful assistant. You have tools available; use them when they help answer the question.".to_string()
}

/// Build the chat-completions request body for a single, standalone prompt.
///
/// Every call produces a fresh conversation: the messages array contains the
/// system prompt plus the user's prompt, with no prior context.
pub fn chat_request_body(model: &str, prompt: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system_prompt() },
            { "role": "user", "content": prompt },
        ],
        "tools": tools::definitions(),
    })
}

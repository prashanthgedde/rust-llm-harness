/// Build the chat-completions request body for a single prompt.
///
/// The messages array contains a system message and the user's prompt.
pub fn chat_request_body(model: &str, prompt: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [
            { "role": "system", "content": "You are a helpful assistant." },
            { "role": "user", "content": prompt },
        ],
    })
}

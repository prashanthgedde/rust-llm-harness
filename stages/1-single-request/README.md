# Stage 1 — Single request

One prompt → one reply.

| File | Role |
|---|---|
| `src/config.rs` | CLI/env config (`clap`) |
| `src/prompt.rs` | Request body |
| `src/llm.rs` | HTTP POST to `/chat/completions` |
| `src/main.rs` | Send prompt, print reply |

Teaches: `clap` config, `reqwest` JSON POST, `serde_json`, `#[tokio::main]` / `async fn`.

Run instructions: root [README](../../README.md#run).

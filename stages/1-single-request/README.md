# Stage 1 — Single request

The smallest useful harness: send **one prompt** to an OpenAI-compatible
chat-completions endpoint and print the reply.

## What it teaches

- Parsing configuration from flags / env with `clap`
- Sending a JSON `POST /chat/completions` with `reqwest`
- Building the request body with `serde_json::json!`
- Reading the reply from `choices[0].message.content`
- Running async code from `main` with `#[tokio::main]`

## Files

| File | Role |
|---|---|
| `src/config.rs` | CLI/env configuration (`base_url`, `model`, `api_key`, `prompt`) |
| `src/prompt.rs` | Builds the request body (system + user message) |
| `src/llm.rs` | `Llm` struct: holds the client + settings, `send()` does the HTTP call |
| `src/main.rs` | Parse config, build `Llm`, send the prompt, print the reply |

## Run

```bash
cargo run -p stage1-single-request -- \
  --model "qwen3.8:27b-q4_K_M" \
  "What is the capital of France?"
```

Expected output:

```
The capital of France is Paris.
```

Use `--base-url` to point at a remote host, e.g.
`--base-url "http://192.168.1.23:11434/v1"`.

### OpenRouter

OpenRouter exposes the same OpenAI-compatible API, so the same code works:

```bash
cargo run -p stage1-single-request -- \
  --base-url "https://openrouter.ai/api/v1" \
  --model "openai/gpt-4o-mini" \
  --api-key "$LLM_API_KEY" \
  "What is the capital of France?"
```

An API key is required (unlike Ollama). See the root README for details.

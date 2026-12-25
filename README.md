# rust-llm-harness

A step-by-step learning project: building a minimal LLM harness in Rust,
one concept at a time.

Each stage is a self-contained Cargo crate under `stages/`. Open a stage's
folder to read just that step; compare stages to see what changed.

## Stages

| Stage | What it adds | Key ideas |
|---|---|---|
| [`1-single-request`](stages/1-single-request) | One prompt → one reply | CLI config (`clap`), `reqwest` JSON POST, `serde_json`, `#[tokio::main]` / `async fn` |
| [`2-tool-calling`](stages/2-tool-calling) | Tool-call loop + `get_current_time` | tool schemas, `tool_calls` → dispatch → `tool` message → re-send, an interactive REPL |

Planned: `3-context` (conversation history), more tools (e.g. web search).

## Requirements

- Rust (edition 2024). Install via [rustup](https://rustup.rs/).
- An OpenAI-compatible chat-completions endpoint. Works with
  [Ollama](https://ollama.com/) locally or a hosted API (e.g. OpenRouter).

## Configuration

Both stages read the same settings from flags or environment variables:

| Flag | Env var | Default | Meaning |
|---|---|---|---|
| `--base-url` | `LLM_BASE_URL` | `http://localhost:11434/v1` | OpenAI-compatible API base URL |
| `--model` | `LLM_MODEL` | (required) | Model name |
| `--api-key` | `LLM_API_KEY` | none | API key (not needed for Ollama) |

Stage 2 also has:

| Flag | Env var | Default | Meaning |
|---|---|---|---|
| `--timezone` | `LLM_TIMEZONE` | `Asia/Kolkata` | Default timezone for the time tool |

Set `LLM_LOG=1` to log the full request/response and tool calls to stderr.

## Running

From the repo root:

```bash
# Stage 1: single request
cargo run -p stage1-single-request -- \
  --model "qwen3.8:27b-q4_K_M" \
  "What is the capital of France?"

# Stage 2: tool calling (interactive REPL; type /quit to exit)
cargo run -p stage2-tool-calling -- \
  --model "qwen3.8:27b-q4_K_M"

# ...or pass a prompt up front, then the REPL starts
cargo run -p stage2-tool-calling -- \
  --model "qwen3.8:27b-q4_K_M" \
  "What time is it in New York?"
```

Point at a different host with `--base-url`, e.g.
`--base-url "http://192.168.1.23:11434/v1"`.

You can also `cd` into a stage and run `cargo run -- ...` there.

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
  [Ollama](https://ollama.com/) locally or a hosted API such as
  [OpenRouter](https://openrouter.ai/).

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

## Running with Ollama (or any OpenAI-compatible server)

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

## Running with OpenRouter

[OpenRouter](https://openrouter.ai/) exposes the same OpenAI-compatible
`/chat/completions` API, so the same code works — just point `--base-url` at
OpenRouter and supply an API key. Model names use `<provider>/<model>` slugs
(list them at `https://openrouter.ai/api/v1/models`).

```bash
export LLM_BASE_URL="https://openrouter.ai/api/v1"
export LLM_API_KEY="sk-or-v1-..."          # from https://openrouter.ai/keys
export LLM_MODEL="openai/gpt-4o-mini"      # or any tool-capable model
```

Then the same commands as above work:

```bash
# Stage 1: single request
cargo run -p stage1-single-request -- "What is the capital of France?"

# Stage 2: tool calling (interactive REPL)
cargo run -p stage2-tool-calling --
```

Or entirely via flags:

```bash
cargo run -p stage2-tool-calling -- \
  --base-url "https://openrouter.ai/api/v1" \
  --model "openai/gpt-4o-mini" \
  --api-key "$LLM_API_KEY" \
  "What time is it in New York?"
```

Notes for OpenRouter:

- An API key is **required** (unlike Ollama). The `Authorization: Bearer` header
  is sent only when `--api-key` / `LLM_API_KEY` is set.
- Tool calling depends on the chosen model; pick a tool-capable model (e.g.
  `openai/gpt-4o-mini`, `anthropic/claude-3.5-sonnet`, `deepseek/deepseek-chat`).
- Errors come back as non-2xx (401 bad key, 402 credits, 429 rate limit); the
  harness prints `HTTP <status>: <body>`. Use `LLM_LOG=1` to see the full body.

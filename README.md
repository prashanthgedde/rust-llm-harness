# rust-llm-harness

Building a minimal LLM harness in Rust, one concept per stage.

## Stages

| Stage | Adds |
|---|---|
| [`1-single-request`](stages/1-single-request) | prompt → reply |
| [`2-tool-calling`](stages/2-tool-calling) | tool-call loop + `get_current_time` |
| [`3-context`](stages/3-context) | conversation history across turns |
| [`4-streaming`](stages/4-streaming) | streamed replies + reasoning toggle |
| [`5-web-search`](stages/5-web-search) | optional Tavily `web_search` tool |

Notes: [`docs/`](docs/) — tool calling, streaming, caching, Rust concepts.

## Setup

- Install Rust (edition 2024) via [rustup](https://rustup.rs/) (MSVC toolchain on Windows).
- Install [Ollama](https://ollama.com/) locally, or use [OpenRouter](https://openrouter.ai/) / any OpenAI-compatible endpoint.
- Run the `cargo run -p ...` commands from the repo root (PowerShell/cmd work too).
- End REPL input with Ctrl-D / Ctrl-Z or type `/quit`.

### Config

- `--base-url` / `LLM_BASE_URL` — default `http://localhost:11434/v1`
- `--model` / `LLM_MODEL` — required (stage 4 can also read it from TOML)
- `--api-key` / `LLM_API_KEY` — needed for OpenRouter, not Ollama
- `--timezone` / `LLM_TIMEZONE` — stage 2+, default `Asia/Kolkata`
- `--think` / `LLM_THINK` — stage 4, default `true`
- `--render` / `LLM_RENDER` — stage 4, `markdown` (default) or `plain`
- `--config` / `LLM_CONFIG` — stage 4+, optional [TOML config](stages/4-streaming/README.md); precedence: flag > env > file > default
- `LLM_LOG=1` — logs full requests/responses and tool calls to stderr

## Run

```bash
# Ollama
cargo run -p stage1-single-request -- --model "qwen3.8:27b-q4_K_M" "What is the capital of France?"
cargo run -p stage2-tool-calling -- --model "qwen3.8:27b-q4_K_M" "What time is it in New York?"
cargo run -p stage3-context -- --model "qwen3.8:27b-q4_K_M"
cargo run -p stage4-streaming -- --model "qwen3:8b" --think false
cargo run -p stage5-web-search -- --model "qwen3:8b" --think false

# OpenRouter (model slugs: https://openrouter.ai/api/v1/models)
export LLM_BASE_URL="https://openrouter.ai/api/v1"
export LLM_API_KEY="sk-or-v1-..."
cargo run -p stage1-single-request -- --model "openai/gpt-4o-mini" "What is the capital of France?"
cargo run -p stage2-tool-calling -- --model "openai/gpt-4o-mini" "What time is it in New York?"
cargo run -p stage3-context -- --model "openai/gpt-4o-mini"
cargo run -p stage4-streaming -- --model "openai/gpt-4o-mini"
cargo run -p stage5-web-search -- --model "openai/gpt-4o-mini"
```

Stages 2–5 also start an interactive REPL when no prompt is given (`/quit` to exit).
Stages 3–5 add `/context` to inspect the conversation history.

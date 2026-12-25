# rust-llm-harness

Building a minimal LLM harness in Rust, one concept per stage.

## Stages

| Stage | Adds |
|---|---|
| [`1-single-request`](stages/1-single-request) | prompt → reply |
| [`2-tool-calling`](stages/2-tool-calling) | tool-call loop + `get_current_time` |

Planned: `3-context`, web search.

## Setup

Rust (edition 2024, [rustup](https://rustup.rs/)) and an OpenAI-compatible endpoint —
[Ollama](https://ollama.com/) or [OpenRouter](https://openrouter.ai/).

Config via flags or env: `LLM_BASE_URL` (default `http://localhost:11434/v1`),
`LLM_MODEL` (required), `LLM_API_KEY` (needed for OpenRouter, not Ollama),
`LLM_TIMEZONE` (stage 2, default `Asia/Kolkata`).
`LLM_LOG=1` logs full requests/responses and tool calls to stderr.

## Run

```bash
# Ollama
cargo run -p stage1-single-request -- --model "qwen3.8:27b-q4_K_M" "What is the capital of France?"
cargo run -p stage2-tool-calling -- --model "qwen3.8:27b-q4_K_M" "What time is it in New York?"

# OpenRouter (model slugs: https://openrouter.ai/api/v1/models)
export LLM_BASE_URL="https://openrouter.ai/api/v1"
export LLM_API_KEY="sk-or-v1-..."
cargo run -p stage1-single-request -- --model "openai/gpt-4o-mini" "What is the capital of France?"
cargo run -p stage2-tool-calling -- --model "openai/gpt-4o-mini" "What time is it in New York?"
```

Stage 2 also starts an interactive REPL (`/quit` to exit) when no prompt is given.

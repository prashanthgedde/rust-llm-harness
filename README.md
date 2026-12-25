# rust-llm-harness

Building a minimal LLM harness in Rust, one concept per stage.

## Stages

| Stage | Adds |
|---|---|
| [`1-single-request`](stages/1-single-request) | prompt → reply |
| [`2-tool-calling`](stages/2-tool-calling) | tool-call loop + `get_current_time` |
| [`3-context`](stages/3-context) | conversation history across turns |
| [`4-streaming`](stages/4-streaming) | streamed replies + reasoning toggle |

Planned: web search.

Notes: [`docs/`](docs/) — tool calling, streaming, caching, Rust concepts.

## Setup

### Linux / macOS

- Install Rust (edition 2024) via [rustup](https://rustup.rs/).
- Install [Ollama](https://ollama.com/) locally, or use [OpenRouter](https://openrouter.ai/) / any OpenAI-compatible endpoint.
- Run the `cargo run -p ...` commands from the repo root.
- End REPL input with Ctrl-D, or type `/quit`.

### Windows

- Install Rust via [rustup](https://rustup.rs/) (select the MSVC toolchain).
- Install [Ollama for Windows](https://ollama.com/download/windows), or point `--base-url` at a remote host.
- Run the same `cargo run -p ...` commands from PowerShell or cmd.
- End REPL input with Ctrl-Z, Enter, or type `/quit`.

### Config

- `--base-url` / `LLM_BASE_URL` — default `http://localhost:11434/v1`
- `--model` / `LLM_MODEL` — required
- `--api-key` / `LLM_API_KEY` — needed for OpenRouter, not Ollama
- `--timezone` / `LLM_TIMEZONE` — stage 2+, default `Asia/Kolkata`
- `--think` / `LLM_THINK` — stage 4, default `true`
- `LLM_LOG=1` — logs full requests/responses and tool calls to stderr

## Run

```bash
# Ollama
cargo run -p stage1-single-request -- --model "qwen3.8:27b-q4_K_M" "What is the capital of France?"
cargo run -p stage2-tool-calling -- --model "qwen3.8:27b-q4_K_M" "What time is it in New York?"
cargo run -p stage3-context -- --model "qwen3.8:27b-q4_K_M"
cargo run -p stage4-streaming -- --model "qwen3:8b" --think false

# OpenRouter (model slugs: https://openrouter.ai/api/v1/models)
export LLM_BASE_URL="https://openrouter.ai/api/v1"
export LLM_API_KEY="sk-or-v1-..."
cargo run -p stage1-single-request -- --model "openai/gpt-4o-mini" "What is the capital of France?"
cargo run -p stage2-tool-calling -- --model "openai/gpt-4o-mini" "What time is it in New York?"
cargo run -p stage3-context -- --model "openai/gpt-4o-mini"
cargo run -p stage4-streaming -- --model "openai/gpt-4o-mini"
```

Stages 2–4 also start an interactive REPL when no prompt is given (`/quit` to exit).
Stages 3–4 add `/context` to inspect the conversation history.

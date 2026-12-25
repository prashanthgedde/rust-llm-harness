# Stage 2 — Tool calling

Adds a **tool-call loop** and one tool, `get_current_time`.

## What it teaches

- Declaring tools to the model via the `tools` field (JSON schema)
- The tool-call loop: model responds with `tool_calls` → you run the tool
  → append a `tool` message with the result → send again → model answers
- An interactive REPL: read lines from stdin, `/quit` to exit
- Why the model shouldn't be trusted to know the current time (it has no clock)

## Files

| File | Role |
|---|---|
| `src/config.rs` | Configuration (`base_url`, `model`, `api_key`, `timezone`, optional prompts) |
| `src/prompt.rs` | Builds the request body, including the `tools` list |
| `src/tools.rs` | Tool definitions + `dispatch()` (name → function) |
| `src/datetime.rs` | Timezone-aware current time via `chrono` + `chrono-tz` |
| `src/llm.rs` | `Llm::send()` now runs the tool-call loop |
| `src/main.rs` | Command-line prompts + interactive REPL |

## Run

```bash
# Interactive REPL
cargo run -p stage2-tool-calling -- --model "qwen3.8:27b-q4_K_M"
# > What time is it in New York?
# > /quit

# Single prompt, then REPL
cargo run -p stage2-tool-calling -- --model "qwen3.8:27b-q4_K_M" "What time is it?"
```

### OpenRouter

The same code works against OpenRouter's OpenAI-compatible endpoint:

```bash
export LLM_BASE_URL="https://openrouter.ai/api/v1"
export LLM_API_KEY="sk-or-v1-..."
export LLM_MODEL="openai/gpt-4o-mini"

cargo run -p stage2-tool-calling --
```

Tool calling depends on the model; pick a tool-capable model. An API key is
required (unlike Ollama). See the root README for details.

With `LLM_LOG=1` you'll see the tool call and its result on stderr:

```
[llm] tool call: get_current_time({"timezone":"America/New_York"})
[llm] tool result: Thursday 2026-12-24 19:30:27 -05:00 EST
```

## How the loop works

1. Send `messages: [system, user]` + `tools`.
2. If the reply has `tool_calls`, run each tool via `tools::dispatch`.
3. Append the assistant message (with `tool_calls`) and a `tool` message per
   result to `messages`, then send again.
4. Repeat until the reply has no `tool_calls` (plain text answer).
   Capped at 8 rounds.

# Stage 2 — Tool calling

Adds a tool-call loop and one tool, `get_current_time`.

| File | Role |
|---|---|
| `src/config.rs` | Config (adds `timezone`) |
| `src/prompt.rs` | Request body with `tools` |
| `src/tools.rs` | Tool definitions + `dispatch()` |
| `src/datetime.rs` | Timezone-aware time (`chrono`, `chrono-tz`) |
| `src/llm.rs` | Tool-call loop |
| `src/main.rs` | Command-line prompts + REPL (`/quit`) |

Loop: send `messages + tools` → if `tool_calls`, run tool, append assistant + `tool`
messages, resend → repeat until plain text (max 8 rounds).

Run instructions: root [README](../../README.md#run).

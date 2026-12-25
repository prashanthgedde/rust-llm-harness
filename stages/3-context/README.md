# Stage 3 — Context

Adds conversation history: each prompt continues the previous turns.

| File | Role |
|---|---|
| `src/config.rs` | Config (same as stage 2) |
| `src/prompt.rs` | Request body from the whole `messages` history |
| `src/tools.rs` | Tool definitions + `dispatch()` |
| `src/datetime.rs` | Timezone-aware time |
| `src/llm.rs` | `Llm` owns `history`; `send(&mut self, ..)` appends user, assistant, tool messages |
| `src/main.rs` | Command-line prompts + REPL (`/quit`) |

`history` starts with the system message; every user prompt, tool call, tool
result, and assistant reply is appended and replayed on the next request.

REPL meta commands: `/quit` exits, `/context` prints the current history (roles,
char counts, tool names, rough token estimate).

Run instructions: root [README](../../README.md#run).

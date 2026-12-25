# Stage 4 — Streaming + reasoning toggle

Streams the reply token-by-token and lets you turn model reasoning on/off.

| File | Role |
|---|---|
| `src/config.rs` | Config (adds `think`) |
| `src/prompt.rs` | Request body with `stream: true` and `think` |
| `src/tools.rs` | Tool definitions + `dispatch()` |
| `src/datetime.rs` | Timezone-aware time |
| `src/llm.rs` | Parses SSE `data:` events, prints text deltas, assembles streamed tool calls |
| `src/main.rs` | REPL (`/quit`); reply is printed while streaming |

Streaming uses `reqwest`'s `stream` feature + `futures_util::StreamExt`. The model
sends `data: {...}` events; `choices[0].delta.content` is printed as it arrives and
`delta.tool_calls` fragments are stitched together by index.

`--think false` (or `LLM_THINK=false`) sends `"think": false` so the model skips its
reasoning tokens — faster replies on simple questions.

Meta commands: `/quit` exits, `/context` prints the current history (roles,
char counts, tool names, rough token estimate).

Run instructions: root [README](../../README.md#run).

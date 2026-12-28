# Stage 4 — Streaming + reasoning toggle

Streams the reply token-by-token and lets you turn model reasoning on/off.

| File | Role |
|---|---|
| `src/config.rs` | CLI/env/TOML config (`think`, `render`, optional `--config`) |
| `src/prompt.rs` | Request body with `stream: true` and `think` |
| `src/tools.rs` | Tool definitions + `dispatch()` |
| `src/datetime.rs` | Timezone-aware time |
| `src/render.rs` | `AgentEvent` + terminal renderer (tool tree, `●` reply, footer) |
| `src/markdown.rs` | Zero-dep line-buffered ANSI Markdown decorator over any `Renderer` |
| `src/llm.rs` | Parses SSE `data:` events, emits render events, assembles streamed tool calls |
| `src/main.rs` | REPL (`❯ ` prompt); reply streams through the chosen renderer |

Streaming uses `reqwest`'s `stream` feature + `futures_util::StreamExt`. The model
sends `data: {...}` events; `choices[0].delta.content` (and `delta.reasoning` when
`--think`) are emitted as render events, and `delta.tool_calls` fragments are
stitched together by index. ANSI chrome is gated by `IsTerminal` + `NO_COLOR`.
`LLM_LOG=1` still dumps raw request/response debug lines separately.

`--think false` (or `LLM_THINK=false`) sends `"think": false` so the model skips its
reasoning tokens — faster replies on simple questions.

`--render markdown` (default, or `LLM_RENDER=markdown`) wraps the terminal renderer
with a zero-dep line-buffered ANSI Markdown decorator on a TTY. Use `--render plain`
for raw Markdown; pipes / `NO_COLOR` pass text through untouched.

Optional TOML via `--config` / `LLM_CONFIG`, else `$HOME/.config/rust-harness/config.toml`
(missing default file is fine). Precedence: flag > env > file > built-in. See
`config.example.toml`. `[search]` is parsed but unused for now.

Meta commands: `/quit` exits, `/context` prints the current history (roles,
char counts, tool names, rough token estimate).

Run instructions: root [README](../../README.md#run).

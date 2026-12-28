# Stage 5 — Web search (Tavily)

Same as [stage 4](../4-streaming), plus an optional `web_search` tool.

`[search]` in TOML configures Tavily (`api_key` required to expose the tool;
`base_url` defaults to `https://api.tavily.com`). See `config.example.toml`.
Network / HTTP / parse errors return as tool content (`error: ...`) so the model
can recover — same as the other tools.

`src/tools.rs` holds a `Tools` value (shared `reqwest::Client`, timezone, optional
search creds) with `definitions()` and async `dispatch()`.

Run instructions: root [README](../../README.md#run).

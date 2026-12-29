# Stage 5 — Web search (Tavily)

Same as [stage 4](../4-streaming), plus optional `web_search` and `fetch_url` tools.

`[search]` in TOML configures Tavily (`api_key` required to expose both tools;
`base_url` defaults to `https://api.tavily.com`). See `config.example.toml`.
`web_search` hits `/search`; `fetch_url` hits `/extract` for full page text.
Network / HTTP / parse errors return as tool content (`error: ...`) so the model
can recover — same as the other tools.

`src/tools/` holds a `Tools` value (`Time`, optional `WebSearch` / `FetchUrl`) with
`definitions()` and async `dispatch()`.

Run instructions: root [README](../../README.md#run).

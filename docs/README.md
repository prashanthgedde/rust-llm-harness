# Learnings

Notes on the non-obvious things learned while building the harness.

| Doc | Covers |
|---|---|
| [tool-calling.md](tool-calling.md) | tool-call loop, roles, `tool_call_id`, errors back to the model |
| [streaming-sse.md](streaming-sse.md) | SSE `data:` events, deltas, reassembling streamed tool calls |
| [context-and-caching.md](context-and-caching.md) | prefill vs decode, KV cache, `cached_tokens`, context overflow + compaction |
| [time-and-duration.md](time-and-duration.md) | `Instant` vs wall clock (`chrono`), why |
| [rust-concepts.md](rust-concepts.md) | `&mut self`, ownership, async/tokio, clap positional `Vec` gotcha |
| [local-llm-quirks.md](local-llm-quirks.md) | reasoning tokens, thinking toggle, model naming, Ollama, VRAM |

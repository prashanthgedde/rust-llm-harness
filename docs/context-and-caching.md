# Context and caching

Two phases per request:

| Phase | Job | Cost driver | Cache helps? |
|---|---|---|---|
| **Prefill** | process prompt → build KV cache | prompt length (less for cached prefix) | yes |
| **Decode** | generate output tokens one by one | number of output tokens × per-token time | no |

So a cached prompt can make prefill cheap but **generation is unchanged**.
The slow 210s request was generation-bound (~2k tokens at ~18 tok/s), with a
small cached prompt.

## Prompt caching

- Implemented by the **serving layer**: Ollama + llama.cpp keep the **KV cache**
  and reuse it when a request shares the same **prefix**.
- Reported as `usage.cached_tokens` (e.g. `cached_tokens: 332 / 336`).
- Not the model, not our Rust code. Hosted providers do their own (often
  opt-in/billing) caching.
- Scope: same model, same Ollama process. Switch model / restart / edit the
  prefix (e.g. system prompt) → cache invalidated.
- Because we append to history, the prefix stays stable → cache hits.

## Context limits

- The window is the **model's trained limit** (qwen3:8b = 32k). Ollama also
  has a runtime `context_length` (must be ≤ the model's limit).
- Over the limit → request fails (HTTP 400) or the server truncates.
- Growth is faster than it looks: reasoning tokens and tool-call JSON/results
  count too (prompt + completion share the window).

## Compaction (next step)

History grows unbounded today. When over budget (e.g. 70–80% of window):

1. **Drop oldest turns** — keep system message + recent messages. Simple.
2. **Summarize oldest turns** — one extra model call; keeps the gist.
3. **Hybrid** — recent turns verbatim + running summary.

`/context` in stages 3–4 prints size (roles, chars, rough `chars/4` tokens).

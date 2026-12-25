# Local LLM quirks

## Ollama

- OpenAI-compatible endpoint: `http://<host>:11434/v1/chat/completions`.
- Model names as `ollama list` shows: `qwen3:8b`, `qwen3.8:27b-q4_K_M`.
- `/api/ps` shows loaded models, VRAM (`size_vram`) and `context_length`.
- Default: one loaded model; switching unloads the other
  (`OLLAMA_MAX_LOADED_MODELS` raises it).
- Version affects features/compatibility (tools, thinking toggle, GPU support)
  more than raw speed.

## Reasoning tokens

- Qwen3 emits `reasoning` tokens before the visible answer (see the `reasoning`
  field in the raw response). They count toward `completion_tokens` and time.
- Toggle: stage 4 sends `"think": false` (`--think false`) — measurable speedup
  on simple questions.
- Check: `LLM_LOG=1` shows raw response + usage.

## Speed

- Generation is the bottleneck: measured ~18 tok/s for a 27B Q4 on the
  RTX PRO 4000 (24 GB), ~65 tok/s for qwen3:8b.
- 210s ≈ ~3.8k generated tokens, not the prompt.
- Free VRAM doesn't speed up generation; it only decides whether you can hold
  the model + KV cache without spilling to CPU.
- Long context slightly slows decode too (attention reads more KV).

## Sizing on a 24 GB GPU

- 27B Q4 ≈ 17 GB fits, 32k context, ~18 tok/s.
- 8B Q4 ≈ 5 GB, ~65 tok/s — good default.
- 14B Q4 ≈ 9 GB — middle ground.
- Two 27B models don't fit together (~35 GB).

## Prompt caching

- Automatic in Ollama/llama.cpp (KV cache for the prefix), reported as
  `cached_tokens`. See [context-and-caching.md](context-and-caching.md).
- No prompt caching in the model itself or in our code.

## Compatibility

- Same code works with OpenRouter: `--base-url https://openrouter.ai/api/v1`,
  `--api-key sk-or-...`, model slugs `openai/gpt-4o-mini`.
- OpenRouter requires a key; Ollama doesn't (we send the header only when set).

# Streaming (SSE)

With `stream: true`, the reply arrives as server-sent events, each line:

```
data: {"choices":[{"delta":{...}}]}
```

Text comes in pieces: `delta.content` (e.g. `"Hel"`, `"lo"`). Print each and
append to the accumulated text. `data: [DONE]` marks the end (skip it).

## Reassembling streamed tool calls

Tool calls are also streamed in fragments. `arguments` is a JSON **string**
that arrives in chunks (`"{\"time"`, `"zone\":..."`) — you can't parse until
the end.

```
delta.tool_calls: [{ "index": 0, "id": "call_abc",
                     "function": { "name": "get_current_time", "arguments": "" } }]
delta.tool_calls: [{ "index": 0, "function": { "arguments": "{\"timezone\":" } }]
delta.tool_calls: [{ "index": 0, "function": { "arguments": "\"America/New_York\"}" } }]
```

- Key fragments by `index` (a response can carry several calls).
- `id` and `name` usually arrive once (first fragment).
- **Concatenate** `arguments` as fragments arrive.
- After the stream, each entry is a complete call → run the normal tool path.

## Notes

- Text and tool calls can be interleaved in the same stream.
- `reqwest` needs the `stream` feature; read with `bytes_stream()` +
  `futures_util::StreamExt`.
- `llm.rs` prints `delta.content` as it arrives and flushes stdout.

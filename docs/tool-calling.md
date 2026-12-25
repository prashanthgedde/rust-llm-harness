# Tool calling

The model never runs code. It **requests** a tool call; your harness runs the
function and feeds the result back.

## Loop

1. Request includes `tools` (JSON schema per tool).
2. Reply has either text (`content`) or `tool_calls` (`content: null`).
3. If `tool_calls`:
   - append the **assistant message** (with `tool_calls`) to history,
   - for each call: read `function.name`, `function.arguments` (a JSON *string*),
     `id`; run `tools::dispatch(...)`,
   - append a **`tool` message** per call: `role: "tool"`, `tool_call_id: id`,
     `content: <result string>`.
4. Resend the whole history. Repeat until the reply has no `tool_calls` (max 8 rounds).

## Details

- `tool_call_id` links a tool result to the call it answers — matters when the
  model emits several calls in one turn.
- Tool errors are sent back as content (`"error: ..."`) so the model can recover.
- Cap rounds to prevent infinite loops.
- Prompt injection vs tool calling: injection = your code always adds context
  (e.g. date); tool calling = the model decides when to ask.
- Adding a tool = one schema in `definitions()` + one arm in `dispatch()`.
  Async tools (e.g. web search) need `dispatch` to become `async fn`.

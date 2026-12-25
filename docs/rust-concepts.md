# Rust concepts

## `&mut self`

- Stage 2 `send` takes `&self` (only reads).
- Stage 3 `send` takes `&mut self` — it pushes to `history`.
- The caller needs `let mut llm = ...` to allow `&mut llm`.
- Alternative design: pass `history: &mut Vec<_>` and keep `send(&self, ..)`.
  `&mut self` lets `Llm` own its history and keeps the caller simple.

## Ownership / borrowing

- `String` vs `&str`: config fields are `String`, cloned into `Llm`.
- `clone()` copies the config values (model, api_key, timezone) so `Llm` can
  own them without borrowing `Config`.
- Borrows cannot span an `.await` while something else mutates — keep
  `self.history` mutations before/after awaits (as we do).

## async / tokio

- `async fn` returns a **future** — nothing runs until it's `.await`ed.
- `.await` is only valid inside `async` code.
- `#[tokio::main]` turns `async fn main` into a normal synchronous `main` that
  builds a runtime and calls `block_on` on your body. The real entry point
  cannot be async.
- Tokio is the runtime: executor, timers, I/O. The syntax is Rust's.

## Error handling

- `Result<T, Box<dyn std::error::Error>>` + `?` — any error type converts.
- Custom error enums (`thiserror`) are the next step when you need to match on
  error kinds.

## clap gotchas

- `#[arg(env = "...")]` reads env vars; `default_value` / `default_value_t`.
- A positional `Vec<String>` is **greedy**: any leftover token becomes a prompt.
  That's why `--think false` was parsed as a prompt (`--think` is a bare switch).
  Fix: `action = ArgAction::Set, num_args = 1`.

## serde_json

- `json!` macro builds values; `Value` is dynamic JSON.
- `json["a"]["b"]` returns `Value::Null` for missing keys — no error.
- `as_str()`, `as_array()`, `as_u64()` → `Option`.
- `tool_calls[].function.arguments` is a JSON **string**, parsed separately.

## Other

- `Instant` vs `chrono` — see [time-and-duration.md](time-and-duration.md).
- `BTreeMap::entry(...).or_insert_with(...)` — accumulate by key (streamed tool calls).
- Workspace: stages are members; `cargo run -p <crate>`; shared
  `[workspace.dependencies]`; a feature enabled in one stage (reqwest `stream`)
  applies to everyone.

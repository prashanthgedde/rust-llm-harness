# Bugbot review standards

Flag PRs that violate these harness conventions.

## Modularity & boundaries

- Keep LLM/HTTP/SSE loop logic, tool dispatch, and CLI rendering cleanly separated.
- Flag ANSI escapes, tree characters, duration/preview formatting, or other display logic in `llm.rs` or `main.rs` — that belongs in a renderer module (e.g. stage 4 `render.rs`).
- Events/data cross module boundaries; formatting stays in the renderer.

## Minimal changes & no over-engineering

- Prefer small, focused diffs. Flag bloated PRs, drive-by refactors, or edits to unrelated stages (`1-single-request` … `3-context`, `fake-llm`) unless the change requires them.
- Flag redundant 2–3 line wrapper methods, unnecessary new crate dependencies, and overly verbose inline tests that restate the same assertion many ways.
- Prefer stdlib (`IsTerminal`, `Instant`, `NO_COLOR`) over new deps for CLI chrome.

## Docs & descriptions

- When files, CLI flags, or user-visible behavior change, flag missing or stale README / module-doc updates.
- Keep docs concise; flag walls of prose that restate the code.

## Rust & harness correctness

- Flag `unwrap()` / `expect()` panics in non-test production code.
- Flag UTF-8 byte-slicing (vs char boundaries), cross-chunk SSE reassembly bugs, and silently swallowed parse/IO errors.
- Flag new behavior without offline `cargo test` coverage (prefer buffer-capture / `fake-llm` tests over live endpoints).

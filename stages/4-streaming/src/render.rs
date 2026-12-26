//! Stage-4 CLI rendering: [`AgentEvent`] in, terminal chrome out.

use std::io::{self, Write};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEvent {
    ThinkingDelta(String),
    StepTools { step: usize, count: usize },
    ToolStart { name: String, args: String, is_last: bool },
    ToolEnd { output: String, ok: bool, elapsed: Duration, is_last: bool },
    TextDelta(String),
    TurnDone { elapsed: Duration, rounds: usize, tool_calls: usize },
}

pub trait Renderer {
    fn render(&mut self, event: AgentEvent);
}

#[allow(dead_code)] // via `Llm::send` in unit tests
pub struct NullRenderer;
impl Renderer for NullRenderer {
    fn render(&mut self, _: AgentEvent) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RenderState { Idle, Thinking, Assistant }

const PREVIEW_CHARS: usize = 100;

pub struct TerminalRenderer<O: Write, E: Write> {
    out: O,
    err: E,
    color: bool,
    state: RenderState,
}

impl TerminalRenderer<io::Stdout, io::Stderr> {
    pub fn stdout() -> Self {
        Self::new(io::stdout(), io::stderr(), color_enabled_for_stdout())
    }
}

impl<O: Write, E: Write> TerminalRenderer<O, E> {
    pub fn new(out: O, err: E, color: bool) -> Self {
        Self { out, err, color, state: RenderState::Idle }
    }

    fn paint(&self, code: &str, text: &str) -> String {
        if self.color { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_string() }
    }

    /// Close Thinking → `\n` on `err`; Assistant → `\n` on `out`; then Idle.
    fn close_stream(&mut self) {
        match self.state {
            RenderState::Thinking => { let _ = write!(self.err, "\n"); let _ = self.err.flush(); }
            RenderState::Assistant => { let _ = write!(self.out, "\n"); let _ = self.out.flush(); }
            RenderState::Idle => {}
        }
        self.state = RenderState::Idle;
    }
}

#[rustfmt::skip]
impl<O: Write, E: Write> Renderer for TerminalRenderer<O, E> {
    fn render(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::ThinkingDelta(text) if !text.is_empty() => {
                if self.state != RenderState::Thinking { self.close_stream(); self.state = RenderState::Thinking; }
                let _ = write!(self.err, "{}", self.paint("2", &text));
                let _ = self.err.flush();
            }
            AgentEvent::StepTools { step, count } => {
                self.close_stream();
                let w = if count == 1 { "tool call" } else { "tool calls" };
                let _ = writeln!(self.err, "{}", self.paint("2", &format!("  step {step} · {count} {w}")));
                let _ = self.err.flush();
            }
            AgentEvent::ToolStart { name, args, is_last } => {
                let b = if is_last { "└─" } else { "├─" };
                let _ = write!(self.err, "{}", self.paint("2", &format!("  {b} {name}({args})")));
                let _ = self.err.flush();
            }
            AgentEvent::ToolEnd { output, ok, elapsed, is_last } => {
                let ms = format!("{}ms", elapsed.as_millis());
                if ok {
                    let _ = write!(self.err, "{}", self.paint("2", &format!("  [{ms}]")));
                } else {
                    let _ = write!(self.err, "{}", self.paint("31", &format!("  [err {ms}]")));
                }
                let preview = preview_text(&output, PREVIEW_CHARS);
                let line = if is_last { format!("     └─ {preview}") } else { format!("  │  └─ {preview}") };
                let _ = writeln!(self.err, "\n{}", self.paint("2", &line));
                let _ = self.err.flush();
            }
            AgentEvent::TextDelta(text) if !text.is_empty() => {
                if self.state == RenderState::Thinking { self.close_stream(); }
                if self.state != RenderState::Assistant {
                    let _ = write!(self.out, "\n{} ", self.paint("1;32", "●"));
                    self.state = RenderState::Assistant;
                }
                let _ = write!(self.out, "{text}");
                let _ = self.out.flush();
            }
            AgentEvent::TurnDone { elapsed, rounds, tool_calls } => {
                // close_stream already wrote a trailing newline for Thinking/Assistant.
                // A leading \n here would add a blank line on a shared TTY cursor.
                let streamed = !matches!(self.state, RenderState::Idle);
                self.close_stream();
                let time = format!("{:.2}s", elapsed.as_secs_f64());
                let line = if tool_calls == 0 {
                    format!("  done · {time}")
                } else {
                    let r = if rounds == 1 { "round" } else { "rounds" };
                    let t = if tool_calls == 1 { "tool" } else { "tools" };
                    format!("  done · {time} · {rounds} {r} · {tool_calls} {t}")
                };
                if streamed {
                    let _ = writeln!(self.err, "{}", self.paint("2", &line));
                } else {
                    let _ = writeln!(self.err, "\n{}", self.paint("2", &line));
                }
                let _ = self.err.flush();
            }
            _ => {}
        }
    }
}

pub fn color_enabled_for_stdout() -> bool {
    io::IsTerminal::is_terminal(&io::stdout()) && std::env::var_os("NO_COLOR").is_none()
}

pub fn prompt_prefix(color: bool) -> String {
    if color { "\x1b[1;36m❯\x1b[0m ".into() } else { "❯ ".into() }
}

pub fn write_repl_prompt(out: &mut impl Write, color: bool) -> io::Result<()> {
    write!(out, "{}", prompt_prefix(color))?;
    out.flush()
}

/// On a TTY, print the one-shot prompt and leave it visible; no-op when piping.
pub fn prepare_oneshot_prompt(out: &mut impl Write, prompt: &str, color: bool) -> io::Result<()> {
    if !io::IsTerminal::is_terminal(&io::stdout()) { return Ok(()); }
    writeln!(out, "{}{prompt}", prompt_prefix(color))?;
    out.flush()
}

fn preview_text(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !out.is_empty() && !space { out.push(' '); space = true; }
        } else {
            out.push(c); space = false;
        }
    }
    if out.chars().count() > max {
        format!("{}…", out.chars().take(max).collect::<String>())
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> TerminalRenderer<Vec<u8>, Vec<u8>> {
        TerminalRenderer::new(Vec::new(), Vec::new(), false)
    }
    fn out(t: &TerminalRenderer<Vec<u8>, Vec<u8>>) -> String {
        String::from_utf8_lossy(&t.out).into_owned()
    }
    fn err(t: &TerminalRenderer<Vec<u8>, Vec<u8>>) -> String {
        String::from_utf8_lossy(&t.err).into_owned()
    }
    fn tool(r: &mut TerminalRenderer<Vec<u8>, Vec<u8>>, name: &str, args: &str, output: &str, ok: bool, ms: u64, last: bool) {
        r.render(AgentEvent::ToolStart { name: name.into(), args: args.into(), is_last: last });
        r.render(AgentEvent::ToolEnd {
            output: output.into(), ok, elapsed: Duration::from_millis(ms), is_last: last,
        });
    }

    #[test]
    fn multi_tool_round_then_streamed_reply() {
        let mut t = r();
        t.render(AgentEvent::StepTools { step: 1, count: 2 });
        tool(&mut t, "get_current_time", r#"{"timezone":"Asia/Kolkata"}"#, "2026-12-25 19:16:04 IST", true, 1, false);
        tool(&mut t, "get_current_time", r#"{"timezone":"Asia/Tokyo"}"#, "2026-12-26 22:46:04 JST", true, 1, true);
        t.render(AgentEvent::TextDelta("Times ready.".into()));
        t.render(AgentEvent::TurnDone { elapsed: Duration::from_millis(1420), rounds: 2, tool_calls: 2 });
        assert_eq!(out(&t), "\n● Times ready.\n");
        assert_eq!(err(&t), concat!(
            "  step 1 · 2 tool calls\n",
            "  ├─ get_current_time({\"timezone\":\"Asia/Kolkata\"})  [1ms]\n",
            "  │  └─ 2026-12-25 19:16:04 IST\n",
            "  └─ get_current_time({\"timezone\":\"Asia/Tokyo\"})  [1ms]\n",
            "     └─ 2026-12-26 22:46:04 JST\n",
            "  done · 1.42s · 2 rounds · 2 tools\n",
        ));
    }

    #[test]
    fn tool_error_shows_err_timing_and_singular_footer() {
        let mut t = r();
        t.render(AgentEvent::StepTools { step: 1, count: 1 });
        tool(&mut t, "get_current_time", r#"{"timezone":"Nope"}"#, "error: unknown timezone", false, 12, true);
        t.render(AgentEvent::TurnDone { elapsed: Duration::from_millis(50), rounds: 1, tool_calls: 1 });
        let e = err(&t);
        assert!(e.contains("[err 12ms]") && e.contains("└─ get_current_time"));
        assert!(e.contains("     └─ error: unknown timezone"));
        assert!(e.contains("done · 0.05s · 1 round · 1 tool\n"));
    }

    #[test]
    fn utf8_multiline_tool_output_truncates_cleanly() {
        let mut t = r();
        t.render(AgentEvent::StepTools { step: 1, count: 1 });
        tool(&mut t, "echo", "{}", &format!("你好世界\n\t{}", "あ".repeat(120)), true, 3, true);
        let e = err(&t);
        let preview = e.lines().find(|l| l.contains("└─ 你好")).unwrap();
        let body = preview.trim_start_matches("     └─ ");
        assert!(preview.ends_with('…') && body.starts_with("你好世界 あ"));
        assert_eq!(body.chars().count(), PREVIEW_CHARS + 1);
    }

    #[test]
    fn thinking_to_tools_to_reply_without_line_collision() {
        let mut t = r();
        t.render(AgentEvent::ThinkingDelta("hmm".into()));
        t.render(AgentEvent::ThinkingDelta("…".into()));
        t.render(AgentEvent::StepTools { step: 1, count: 1 });
        tool(&mut t, "get_current_time", "{}", "now", true, 1, true);
        t.render(AgentEvent::TextDelta("Here".into()));
        t.render(AgentEvent::TextDelta(" you go.".into()));
        t.render(AgentEvent::TurnDone { elapsed: Duration::from_millis(900), rounds: 2, tool_calls: 1 });
        assert_eq!(out(&t), "\n● Here you go.\n");
        let e = err(&t);
        assert!(e.starts_with("hmm…\n  step 1 · 1 tool call\n"));
        assert!(e.contains("  done · 0.90s · 2 rounds · 1 tool\n"));
    }

    #[test]
    fn zero_tool_footer_omits_rounds_and_tools() {
        let mut t = r();
        t.render(AgentEvent::TextDelta("Hi!".into()));
        t.render(AgentEvent::TurnDone { elapsed: Duration::from_millis(640), rounds: 1, tool_calls: 0 });
        assert_eq!(out(&t), "\n● Hi!\n");
        assert_eq!(err(&t), "  done · 0.64s\n");
    }
}

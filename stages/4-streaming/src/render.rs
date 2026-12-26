//! Terminal UX for stage 4: events in, formatted output out.
//!
//! `llm` emits [`AgentEvent`]s with no knowledge of ANSI, trees, or TTYs.
//! This module owns color gating, `RenderState` transitions, truncation,
//! duration labels, and the REPL prompt helpers used by `main`.

use std::io::{self, Write};
use std::time::Duration;

/// Events produced by the agent loop; the renderer decides how to show them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEvent {
    ThinkingDelta(String),
    StepTools { step: usize, count: usize },
    ToolStart { name: String, args: String, is_last: bool },
    ToolEnd {
        output: String,
        ok: bool,
        elapsed: Duration,
        is_last: bool,
    },
    TextDelta(String),
    TurnDone {
        elapsed: Duration,
        rounds: usize,
        tool_calls: usize,
    },
}

/// Sink for [`AgentEvent`]s.
pub trait Renderer {
    fn render(&mut self, event: AgentEvent);
}

/// Renderer that discards every event (keeps unit tests quiet).
#[allow(dead_code)] // constructed via `Llm::send` in unit tests
pub struct NullRenderer;

impl Renderer for NullRenderer {
    fn render(&mut self, _event: AgentEvent) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RenderState {
    Idle,
    Thinking,
    Assistant,
}

const PREVIEW_CHARS: usize = 100;

/// ANSI-aware terminal renderer writing reply text to `out` and chrome to `err`.
pub struct TerminalRenderer<O: Write, E: Write> {
    out: O,
    err: E,
    color: bool,
    state: RenderState,
}

impl TerminalRenderer<io::Stdout, io::Stderr> {
    /// Live stdout/stderr renderer; color when stdout is a TTY and `NO_COLOR` is unset.
    pub fn stdout() -> Self {
        Self::new(io::stdout(), io::stderr(), color_enabled_for_stdout())
    }
}

impl<O: Write, E: Write> TerminalRenderer<O, E> {
    /// Construct with explicit writers (tests pass `Vec<u8>` buffers) and color flag.
    pub fn new(out: O, err: E, color: bool) -> Self {
        Self {
            out,
            err,
            color,
            state: RenderState::Idle,
        }
    }

    // --- event handlers ----------------------------------------------------

    fn on_thinking_delta(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.state != RenderState::Thinking {
            self.close_open_stream();
            self.state = RenderState::Thinking;
        }
        let _ = write!(self.err, "{}", self.paint_dim(text));
        let _ = self.err.flush();
    }

    fn on_step_tools(&mut self, step: usize, count: usize) {
        self.close_stream_before_tools();
        let call_word = if count == 1 {
            "tool call"
        } else {
            "tool calls"
        };
        let line = format!("  step {step} · {count} {call_word}");
        let _ = writeln!(self.err, "{}", self.paint_dim(&line));
        let _ = self.err.flush();
    }

    fn on_tool_start(&mut self, name: &str, args: &str, is_last: bool) {
        let branch = if is_last { "└─" } else { "├─" };
        let line = format!("  {branch} {name}({args})");
        let _ = write!(self.err, "{}", self.paint_dim(&line));
        let _ = self.err.flush();
    }

    fn on_tool_end(&mut self, output: &str, ok: bool, elapsed: Duration, is_last: bool) {
        self.write_tool_timing(ok, elapsed);
        let _ = writeln!(self.err);

        let preview = preview_text(output, PREVIEW_CHARS);
        let preview_line = tool_preview_line(&preview, is_last);
        let _ = writeln!(self.err, "{}", self.paint_dim(&preview_line));
        let _ = self.err.flush();
    }

    fn on_text_delta(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.state == RenderState::Thinking {
            self.finish_thinking_line();
        }
        if self.state != RenderState::Assistant {
            self.begin_assistant_reply();
        }
        let _ = write!(self.out, "{text}");
        let _ = self.out.flush();
    }

    fn on_turn_done(&mut self, elapsed: Duration, rounds: usize, tool_calls: usize) {
        // Open stream lines are terminated by the footer's leading newline.
        self.state = RenderState::Idle;
        let line = turn_footer_line(elapsed, rounds, tool_calls);
        let _ = writeln!(self.err, "\n{}", self.paint_dim(&line));
        let _ = self.err.flush();
    }

    // --- state transitions -------------------------------------------------

    /// Close Thinking/Assistant before a tool block so lines never collide.
    fn close_stream_before_tools(&mut self) {
        if matches!(self.state, RenderState::Thinking | RenderState::Assistant) {
            let _ = write!(self.err, "\n");
            let _ = self.err.flush();
            self.state = RenderState::Idle;
        }
    }

    fn close_open_stream(&mut self) {
        if matches!(self.state, RenderState::Thinking | RenderState::Assistant) {
            let _ = writeln!(self.err);
            let _ = self.err.flush();
        }
        self.state = RenderState::Idle;
    }

    fn finish_thinking_line(&mut self) {
        let _ = write!(self.err, "\n");
        let _ = self.err.flush();
        self.state = RenderState::Idle;
    }

    fn begin_assistant_reply(&mut self) {
        let bullet = self.paint_bold_green("●");
        let _ = write!(self.out, "\n{bullet} ");
        self.state = RenderState::Assistant;
    }

    fn write_tool_timing(&mut self, ok: bool, elapsed: Duration) {
        let timing = format_millis(elapsed);
        if ok {
            let label = format!("  [{timing}]");
            let _ = write!(self.err, "{}", self.paint_dim(&label));
        } else {
            let label = format!("  [err {timing}]");
            let _ = write!(self.err, "{}", self.paint_red(&label));
        }
    }

    // --- ANSI helpers ------------------------------------------------------

    fn paint_dim(&self, s: &str) -> String {
        if self.color {
            format!("\x1b[2m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }

    fn paint_bold_green(&self, s: &str) -> String {
        if self.color {
            format!("\x1b[1;32m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }

    fn paint_red(&self, s: &str) -> String {
        if self.color {
            format!("\x1b[31m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
}

impl<O: Write, E: Write> Renderer for TerminalRenderer<O, E> {
    fn render(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::ThinkingDelta(text) => self.on_thinking_delta(&text),
            AgentEvent::StepTools { step, count } => self.on_step_tools(step, count),
            AgentEvent::ToolStart {
                name,
                args,
                is_last,
            } => self.on_tool_start(&name, &args, is_last),
            AgentEvent::ToolEnd {
                output,
                ok,
                elapsed,
                is_last,
            } => self.on_tool_end(&output, ok, elapsed, is_last),
            AgentEvent::TextDelta(text) => self.on_text_delta(&text),
            AgentEvent::TurnDone {
                elapsed,
                rounds,
                tool_calls,
            } => self.on_turn_done(elapsed, rounds, tool_calls),
        }
    }
}

// --- CLI prompt helpers (used by `main`) -----------------------------------

/// Whether the live CLI should use ANSI colors on stdout.
pub fn color_enabled_for_stdout() -> bool {
    io::IsTerminal::is_terminal(&io::stdout()) && std::env::var_os("NO_COLOR").is_none()
}

/// Bold cyan `❯ ` for the interactive REPL prompt when color is enabled.
pub fn prompt_prefix(color: bool) -> String {
    if color {
        "\x1b[1;36m❯\x1b[0m ".to_string()
    } else {
        "❯ ".to_string()
    }
}

/// Write the REPL input prompt (`❯ `) to stdout.
pub fn write_repl_prompt(out: &mut impl Write, color: bool) -> io::Result<()> {
    write!(out, "{}", prompt_prefix(color))?;
    out.flush()
}

/// On a TTY, briefly echo a one-shot prompt then clear the line.
///
/// When stdout is not a terminal (piping), does nothing so the stream stays clean.
pub fn prepare_oneshot_prompt(out: &mut impl Write, prompt: &str, color: bool) -> io::Result<()> {
    if !io::IsTerminal::is_terminal(&io::stdout()) {
        return Ok(());
    }
    write!(out, "{}{prompt}", prompt_prefix(color))?;
    out.flush()?;
    // Clear the echoed prompt line before the renderer owns the screen.
    write!(out, "\r\x1b[2K")?;
    out.flush()
}

// --- pure formatting helpers -----------------------------------------------

fn tool_preview_line(preview: &str, is_last: bool) -> String {
    if is_last {
        format!("     └─ {preview}")
    } else {
        format!("  │  └─ {preview}")
    }
}

fn turn_footer_line(elapsed: Duration, rounds: usize, tool_calls: usize) -> String {
    let time = format_secs(elapsed);
    if tool_calls > 0 {
        format!("  done · {time} · {rounds} rounds · {tool_calls} tools")
    } else {
        format!("  done · {time}")
    }
}

fn format_millis(d: Duration) -> String {
    format!("{}ms", d.as_millis())
}

fn format_secs(d: Duration) -> String {
    // Two-decimal seconds for the footer (e.g. 0.64s, 1.42s).
    format!("{:.2}s", d.as_secs_f64())
}

/// Collapse whitespace to single spaces and truncate at `max` Unicode scalars.
fn preview_text(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !out.is_empty() && !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    let count = out.chars().count();
    if count > max {
        let truncated: String = out.chars().take(max).collect();
        format!("{truncated}…")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer() -> TerminalRenderer<Vec<u8>, Vec<u8>> {
        TerminalRenderer::new(Vec::new(), Vec::new(), false)
    }

    fn out_str(r: &TerminalRenderer<Vec<u8>, Vec<u8>>) -> String {
        String::from_utf8_lossy(&r.out).into_owned()
    }

    fn err_str(r: &TerminalRenderer<Vec<u8>, Vec<u8>>) -> String {
        String::from_utf8_lossy(&r.err).into_owned()
    }

    #[test]
    fn two_tool_calls_then_streamed_reply() {
        let mut r = renderer();
        r.render(AgentEvent::StepTools { step: 1, count: 2 });
        r.render(AgentEvent::ToolStart {
            name: "get_current_time".into(),
            args: r#"{"timezone":"Asia/Kolkata"}"#.into(),
            is_last: false,
        });
        r.render(AgentEvent::ToolEnd {
            output: "2026-12-25 19:16:04 IST".into(),
            ok: true,
            elapsed: Duration::from_millis(1),
            is_last: false,
        });
        r.render(AgentEvent::ToolStart {
            name: "get_current_time".into(),
            args: r#"{"timezone":"Asia/Tokyo"}"#.into(),
            is_last: true,
        });
        r.render(AgentEvent::ToolEnd {
            output: "2026-12-26 22:46:04 JST".into(),
            ok: true,
            elapsed: Duration::from_millis(1),
            is_last: true,
        });
        r.render(AgentEvent::TextDelta("Times ready.".into()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::from_millis(1420),
            rounds: 2,
            tool_calls: 2,
        });

        assert_eq!(out_str(&r), "\n● Times ready.");
        let expected = concat!(
            "  step 1 · 2 tool calls\n",
            "  ├─ get_current_time({\"timezone\":\"Asia/Kolkata\"})  [1ms]\n",
            "  │  └─ 2026-12-25 19:16:04 IST\n",
            "  └─ get_current_time({\"timezone\":\"Asia/Tokyo\"})  [1ms]\n",
            "     └─ 2026-12-26 22:46:04 JST\n",
            "\n",
            "  done · 1.42s · 2 rounds · 2 tools\n",
        );
        assert_eq!(err_str(&r), expected);
    }

    #[test]
    fn tool_error_formatting() {
        let mut r = renderer();
        r.render(AgentEvent::StepTools { step: 1, count: 1 });
        r.render(AgentEvent::ToolStart {
            name: "get_current_time".into(),
            args: r#"{"timezone":"Nope"}"#.into(),
            is_last: true,
        });
        r.render(AgentEvent::ToolEnd {
            output: "error: unknown timezone".into(),
            ok: false,
            elapsed: Duration::from_millis(12),
            is_last: true,
        });
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::from_millis(50),
            rounds: 1,
            tool_calls: 1,
        });

        let err = err_str(&r);
        assert!(err.contains("[err 12ms]"), "err={err:?}");
        assert!(err.contains("└─ get_current_time"));
        assert!(err.contains("     └─ error: unknown timezone"));
    }

    #[test]
    fn multiline_and_long_utf8_tool_output_truncates() {
        let mut r = renderer();
        // Multi-line whitespace collapse + long UTF-8 (multi-byte chars).
        // 4 CJK + space + 120 kana → well over the 100-char preview cap.
        let long = format!("你好世界\n\t{}", "あ".repeat(120));
        r.render(AgentEvent::StepTools { step: 1, count: 1 });
        r.render(AgentEvent::ToolStart {
            name: "echo".into(),
            args: "{}".into(),
            is_last: true,
        });
        r.render(AgentEvent::ToolEnd {
            output: long,
            ok: true,
            elapsed: Duration::from_millis(3),
            is_last: true,
        });

        let err = err_str(&r);
        let preview_line = err
            .lines()
            .find(|l| l.contains("└─ 你好"))
            .expect("preview line");
        // Collapsed to single spaces, truncated at 100 chars + ellipsis.
        assert!(preview_line.ends_with('…'), "line={preview_line:?}");
        let after = preview_line.trim_start_matches("     └─ ");
        assert_eq!(after.chars().count(), PREVIEW_CHARS + 1); // 100 + …
        assert!(!preview_line.contains('\n'));
        assert!(!preview_line.contains('\t'));
        assert!(after.starts_with("你好世界 あ"));
    }

    #[test]
    fn thinking_to_tools_to_assistant_no_line_collision() {
        let mut r = renderer();
        r.render(AgentEvent::ThinkingDelta("hmm".into()));
        r.render(AgentEvent::ThinkingDelta("…".into()));
        r.render(AgentEvent::StepTools { step: 1, count: 1 });
        r.render(AgentEvent::ToolStart {
            name: "get_current_time".into(),
            args: "{}".into(),
            is_last: true,
        });
        r.render(AgentEvent::ToolEnd {
            output: "now".into(),
            ok: true,
            elapsed: Duration::from_millis(1),
            is_last: true,
        });
        r.render(AgentEvent::TextDelta("Here".into()));
        r.render(AgentEvent::TextDelta(" you go.".into()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::from_millis(900),
            rounds: 2,
            tool_calls: 1,
        });

        assert_eq!(out_str(&r), "\n● Here you go.");
        let err = err_str(&r);
        // Thinking closed with newline before step header; no glued lines.
        assert!(
            err.starts_with("hmm…\n  step 1 · 1 tool call\n"),
            "err={err:?}"
        );
        assert!(err.contains("\n  done · 0.90s · 2 rounds · 1 tools\n"));
    }

    #[test]
    fn zero_tool_turn_footer_omits_rounds_and_tools() {
        let mut r = renderer();
        r.render(AgentEvent::TextDelta("Hi!".into()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::from_millis(640),
            rounds: 1,
            tool_calls: 0,
        });

        assert_eq!(out_str(&r), "\n● Hi!");
        assert_eq!(err_str(&r), "\n  done · 0.64s\n");
    }

    #[test]
    fn empty_text_deltas_do_not_print_bullet() {
        let mut r = renderer();
        r.render(AgentEvent::TextDelta(String::new()));
        r.render(AgentEvent::TextDelta(String::new()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::from_millis(10),
            rounds: 1,
            tool_calls: 0,
        });
        assert_eq!(out_str(&r), "");
        assert_eq!(err_str(&r), "\n  done · 0.01s\n");
    }

    #[test]
    fn preview_respects_utf8_char_boundaries() {
        let s = "á".repeat(150);
        let p = preview_text(&s, 10);
        assert_eq!(p.chars().count(), 11);
        assert!(p.ends_with('…'));
        assert_eq!(p.chars().take(10).collect::<String>(), "á".repeat(10));
    }
}

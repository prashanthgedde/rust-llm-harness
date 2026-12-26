//! Block-buffered [`termimad`] Markdown decorator over any [`Renderer`].

use crate::render::{AgentEvent, Renderer};
use termimad::MadSkin;

/// Buffers streamed Markdown and renders completed blocks with [`MadSkin`].
///
/// When `color` is false, deltas pass through unchanged (raw Markdown for pipes).
pub struct MarkdownRenderer<R: Renderer> {
    inner: R,
    color: bool,
    buf: String,
    in_code_block: bool,
    emitted: bool,
    skin: MadSkin,
}

impl<R: Renderer> MarkdownRenderer<R> {
    pub fn new(inner: R, color: bool) -> Self {
        Self {
            inner,
            color,
            buf: String::new(),
            in_code_block: false,
            emitted: false,
            skin: MadSkin::default(),
        }
    }

    /// Emit any buffered Markdown. Call on stream errors before dropping.
    pub fn finish(&mut self) {
        if !self.color {
            return;
        }
        self.flush();
        self.in_code_block = false;
        // Error paths never see `TurnDone`, so close the assistant line ourselves.
        if std::mem::take(&mut self.emitted) {
            self.inner.render(AgentEvent::TextDelta("\n".into()));
        }
    }

    fn finish_for_chrome(&mut self) {
        if self.color {
            self.flush();
            self.in_code_block = false;
            self.emitted = false;
        }
    }

    fn emit_block(&mut self, src: &str) {
        if src.is_empty() {
            return;
        }
        // `width: None` avoids heading centering / HR padding after TerminalRenderer's `● `.
        let mut out = self.skin.text(src, None).to_string();
        // termimad always appends `\n`; TerminalRenderer::close_stream adds the chrome newline.
        if out.ends_with('\n') {
            out.pop();
        }
        if out.is_empty() {
            return;
        }
        if self.emitted {
            out.insert(0, '\n');
        }
        self.emitted = true;
        self.inner.render(AgentEvent::TextDelta(out));
    }

    fn drain_ready(&mut self) {
        while let Some((end, in_code)) = next_boundary(&self.buf, self.in_code_block) {
            let block: String = self.buf.drain(..end).collect();
            self.in_code_block = in_code;
            self.emit_block(&block);
        }
    }

    fn flush(&mut self) {
        self.drain_ready();
        let block = std::mem::take(&mut self.buf);
        self.emit_block(&block);
    }

    fn fence_open(&self) -> bool {
        fence_open_after(&self.buf, self.in_code_block)
    }
}

impl<R: Renderer> Renderer for MarkdownRenderer<R> {
    fn render(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::TextDelta(text) if text.is_empty() => {}
            AgentEvent::TextDelta(text) if !self.color => {
                self.inner.render(AgentEvent::TextDelta(text));
            }
            AgentEvent::TextDelta(text) => {
                self.buf.push_str(&text);
                self.drain_ready();
            }
            AgentEvent::TurnDone { .. } => {
                self.finish_for_chrome();
                self.inner.render(event);
            }
            AgentEvent::ThinkingDelta(_) if self.fence_open() => {
                // Keep an unfinished fence buffered; thinking is rendered on stderr.
                // TerminalRenderer closes the assistant stream, so the next block
                // must start a fresh `●` line without a leading newline.
                self.inner.render(event);
                self.emitted = false;
            }
            other => {
                self.finish_for_chrome();
                self.inner.render(other);
            }
        }
    }
}

fn is_fence_line(line: &str) -> bool {
    let indent = line.bytes().take_while(|b| *b == b' ').count();
    indent <= 3 && line[indent..].starts_with("```")
}

fn fence_open_after(buf: &str, mut in_code: bool) -> bool {
    let mut from = 0;
    while let Some(rel) = buf[from..].find('\n') {
        let nl = from + rel;
        let line = buf[from..nl].strip_suffix('\r').unwrap_or(&buf[from..nl]);
        if is_fence_line(line) {
            in_code = !in_code;
        }
        from = nl + 1;
    }
    in_code
}

/// Next flush end: closed fence line, or `\n\n` outside a fence. `in_code` is state at `buf` start.
fn next_boundary(buf: &str, mut in_code: bool) -> Option<(usize, bool)> {
    let mut from = 0;
    while let Some(rel) = buf[from..].find('\n') {
        let nl = from + rel;
        let line = buf[from..nl].strip_suffix('\r').unwrap_or(&buf[from..nl]);
        if is_fence_line(line) {
            if in_code {
                return Some((nl + 1, false));
            }
            in_code = true;
        } else if !in_code && buf[nl + 1..].starts_with('\n') {
            return Some((nl + 2, false));
        }
        from = nl + 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Default)]
    struct Capture(String);
    impl Renderer for Capture {
        fn render(&mut self, event: AgentEvent) {
            if let AgentEvent::TextDelta(s) = event {
                self.0.push_str(&s);
            }
        }
    }

    fn done() -> AgentEvent {
        AgentEvent::TurnDone { elapsed: Duration::ZERO, rounds: 1, tool_calls: 0 }
    }

    #[test]
    fn buffers_until_turn_done_and_strips_markers() {
        let mut r = MarkdownRenderer::new(Capture::default(), true);
        r.render(AgentEvent::TextDelta("### Hi **there**".into()));
        assert!(r.inner.0.is_empty(), "partial block stays buffered");
        r.render(done());
        let t = &r.inner.0;
        assert!(!t.contains("###") && !t.contains("**"), "{t:?}");
        assert!(t.contains('\u{1b}'), "expected ANSI, got {t:?}");
        assert!(t.contains("Hi") && t.contains("there"));
        assert!(!t.ends_with('\n'), "chrome owns the trailing newline, got {t:?}");
    }

    #[test]
    fn fence_blank_line_does_not_split_block() {
        let mut r = MarkdownRenderer::new(Capture::default(), true);
        r.render(AgentEvent::TextDelta("  ```\nline1\n\nline2\n  ```\n### After\n".into()));
        r.render(done());
        let t = &r.inner.0;
        assert!(t.contains("line1") && t.contains("line2"), "{t:?}");
        assert!(!t.contains("###"), "{t:?}");
        assert!(t.contains("After"));
    }

    #[test]
    fn thinking_does_not_break_open_fence() {
        let mut r = MarkdownRenderer::new(Capture::default(), true);
        r.render(AgentEvent::TextDelta("```\n**code**\n".into()));
        r.render(AgentEvent::ThinkingDelta("…".into()));
        r.render(AgentEvent::TextDelta("```\n".into()));
        r.render(done());
        let t = &r.inner.0;
        assert!(t.contains("**code**"), "code must stay literal, got {t:?}");
        assert!(!t.contains(&format!("\u{1b}[1mcode")), "{t:?}");
    }

    #[test]
    fn color_false_passthrough() {
        let mut r = MarkdownRenderer::new(Capture::default(), false);
        let raw = "### Hello\n- **bold**\n```\n**x**\n```\n";
        r.render(AgentEvent::TextDelta(raw.into()));
        r.render(done());
        assert_eq!(r.inner.0, raw);
    }

    #[test]
    fn finish_closes_unterminated_error_reply() {
        let mut r = MarkdownRenderer::new(Capture::default(), true);
        r.render(AgentEvent::TextDelta("\n".into()));
        r.finish();
        assert!(r.inner.0.is_empty(), "{:?}", r.inner.0);
        r.render(AgentEvent::TextDelta("partial".into()));
        r.finish();
        assert!(r.inner.0.ends_with('\n'), "{:?}", r.inner.0);
        assert!(r.inner.0.contains("partial"));
    }
}

//! Line-buffered ANSI Markdown decorator over any [`Renderer`].

use crate::render::{AgentEvent, Renderer};

const BOLD: &str = "\x1b[1m";
const BOLD_CYAN: &str = "\x1b[1;36m";
const CYAN: &str = "\x1b[36m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";
const HR: &str = "────────────────────";

/// Formats streamed Markdown into ANSI. `color == false` passes text through.
pub struct MarkdownRenderer<R: Renderer> {
    inner: R,
    color: bool,
    buf: String,
    in_code: bool,
}

impl<R: Renderer> MarkdownRenderer<R> {
    pub fn new(inner: R, color: bool) -> Self {
        Self { inner, color, buf: String::new(), in_code: false }
    }

    fn flush(&mut self) {
        if self.buf.is_empty() {
            return;
        }
        let line = std::mem::take(&mut self.buf);
        let out = self.format_line(&line);
        self.inner.render(AgentEvent::TextDelta(out));
    }

    fn format_line(&mut self, line: &str) -> String {
        let t = line.trim_start();
        if self.in_code {
            if t.starts_with("```") { self.in_code = false; return format!("{DIM}{t}{RESET}"); }
            return format!("{DIM}  {line}{RESET}");
        }
        if t.starts_with("```") { self.in_code = true; return format!("{DIM}{t}{RESET}"); }
        let b = t.as_bytes();
        if b.len() >= 3 && matches!(b[0], b'-' | b'*' | b'_') && t.bytes().all(|c| c == b[0]) {
            return format!("{DIM}{HR}{RESET}");
        }
        let n = t.bytes().take_while(|&c| c == b'#').count();
        if (1..=6).contains(&n) {
            if let Some(title) = t.get(n..).and_then(|s| s.strip_prefix(' ')) {
                // format_inline inserts RESET after bold/code; restore BOLD_CYAN so the
                // rest of the heading stays cyan (and trailing text after **...** does too).
                let title = format_inline(title).replace(RESET, BOLD_CYAN);
                return format!("{}{BOLD_CYAN}{title}{RESET}", &line[..line.len() - t.len()]);
            }
        }
        if let Some(body) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            return format!("{}• {}", &line[..line.len() - t.len()], format_inline(body));
        }
        format_inline(line)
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
                while let Some(i) = self.buf.find('\n') {
                    let line: String = self.buf.drain(..=i).collect();
                    let mut out = self.format_line(line.trim_end_matches('\n'));
                    out.push('\n');
                    self.inner.render(AgentEvent::TextDelta(out));
                }
            }
            AgentEvent::TurnDone { .. } => {
                self.flush();
                self.in_code = false;
                self.inner.render(event);
            }
            other => { self.flush(); self.inner.render(other); }
        }
    }
}

fn format_inline(s: &str) -> String {
    let (mut out, b, mut i) = (String::with_capacity(s.len()), s.as_bytes(), 0);
    while i < b.len() {
        if b[i] == b'*' && b.get(i + 1) == Some(&b'*') {
            if let Some(rel) = s[i + 2..].find("**") {
                let end = i + 2 + rel;
                out.push_str(BOLD); out.push_str(&s[i + 2..end]); out.push_str(RESET);
                i = end + 2; continue;
            }
        }
        if b[i] == b'`' {
            if let Some(rel) = s[i + 1..].find('`') {
                let end = i + 1 + rel;
                out.push_str(CYAN); out.push_str(&s[i + 1..end]); out.push_str(RESET);
                i = end + 1; continue;
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Default)]
    struct Capture(String);
    impl Renderer for Capture {
        fn render(&mut self, event: AgentEvent) {
            if let AgentEvent::TextDelta(s) = event { self.0.push_str(&s); }
        }
    }

    fn done() -> AgentEvent {
        AgentEvent::TurnDone { elapsed: Duration::ZERO, rounds: 1, tool_calls: 0 }
    }

    #[test]
    fn headings_bullets_and_inline() {
        let mut r = MarkdownRenderer::new(Capture::default(), true);
        r.render(AgentEvent::TextDelta("## Hello\n- **bold** and `code`\n".into()));
        r.render(done());
        assert_eq!(
            r.inner.0,
            format!("{BOLD_CYAN}Hello{RESET}\n• {BOLD}bold{RESET} and {CYAN}code{RESET}\n")
        );
    }

    #[test]
    fn fence_skips_inline_and_hr() {
        let mut r = MarkdownRenderer::new(Capture::default(), true);
        r.render(AgentEvent::TextDelta("```\n**x**\n```\n---\n".into()));
        r.render(done());
        assert!(r.inner.0.contains(&format!("{DIM}  **x**{RESET}")));
        assert!(r.inner.0.contains(&format!("{DIM}{HR}{RESET}")));
    }

    #[test]
    fn color_false_passthrough() {
        let mut r = MarkdownRenderer::new(Capture::default(), false);
        let raw = "### Hi\n- **b**\n";
        r.render(AgentEvent::TextDelta(raw.into()));
        r.render(done());
        assert_eq!(r.inner.0, raw);
    }

    #[test]
    fn heading_formats_inline_bold_and_keeps_cyan() {
        let mut r = MarkdownRenderer::new(Capture::default(), true);
        r.render(AgentEvent::TextDelta("### 1. **Population Size** trailing\n".into()));
        r.render(done());
        let out = &r.inner.0;
        assert!(!out.contains("**"), "literal ** must be stripped");
        assert!(out.contains("Population Size"));
        assert!(out.contains(BOLD_CYAN), "heading must stay BOLD_CYAN");
        // After bold closes, trailing text must still be under BOLD_CYAN (RESET→BOLD_CYAN).
        let bold_pop = format!("{BOLD}Population Size{BOLD_CYAN} trailing{RESET}");
        assert!(
            out.contains(&format!("{BOLD_CYAN}1. {bold_pop}")),
            "expected cyan heading with bold title and cyan trailing, got {out:?}"
        );
    }
}

//! Line-buffered ANSI Markdown decorator over any [`Renderer`].

use crate::render::{AgentEvent, Renderer};

const BOLD: &str = "\x1b[1m";
const BOLD_CYAN: &str = "\x1b[1;36m";
const CYAN: &str = "\x1b[36m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";
const HR: &str = "────────────────────";

/// Formats streamed Markdown `TextDelta`s into ANSI before delegating.
///
/// When `color` is false, deltas pass through unchanged (raw Markdown for pipes).
pub struct MarkdownRenderer<R: Renderer> {
    inner: R,
    color: bool,
    buf: String,
    in_code_block: bool,
}

impl<R: Renderer> MarkdownRenderer<R> {
    pub fn new(inner: R, color: bool) -> Self {
        Self {
            inner,
            color,
            buf: String::new(),
            in_code_block: false,
        }
    }

    fn flush_buf(&mut self) {
        if self.buf.is_empty() {
            return;
        }
        let line = std::mem::take(&mut self.buf);
        let formatted = self.format_line(&line);
        self.inner.render(AgentEvent::TextDelta(formatted));
    }

    fn emit_line(&mut self, line: &str, with_newline: bool) {
        let mut formatted = self.format_line(line);
        if with_newline {
            formatted.push('\n');
        }
        self.inner.render(AgentEvent::TextDelta(formatted));
    }

    fn format_line(&mut self, line: &str) -> String {
        let trimmed = line.trim_start();

        if self.in_code_block {
            if is_fence(trimmed) {
                self.in_code_block = false;
                return format!("{DIM}{trimmed}{RESET}");
            }
            return format!("{DIM}  {line}{RESET}");
        }

        if is_fence(trimmed) {
            self.in_code_block = true;
            return format!("{DIM}{trimmed}{RESET}");
        }

        if is_horizontal_rule(trimmed) {
            return format!("{DIM}{HR}{RESET}");
        }

        if let Some(title) = heading_title(trimmed) {
            let indent = &line[..line.len() - trimmed.len()];
            return format!("{indent}{BOLD_CYAN}{title}{RESET}");
        }

        if let Some((indent, body)) = list_item(line) {
            return format!("{indent}• {}", format_inline(body));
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
                while let Some(pos) = self.buf.find('\n') {
                    let line = self.buf[..pos].to_string();
                    self.buf.drain(..=pos);
                    self.emit_line(&line, true);
                }
            }
            AgentEvent::TurnDone { .. } => {
                self.flush_buf();
                self.in_code_block = false;
                self.inner.render(event);
            }
            other => {
                self.flush_buf();
                self.inner.render(other);
            }
        }
    }
}

fn is_fence(trimmed: &str) -> bool {
    trimmed.starts_with("```")
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    let bytes = trimmed.as_bytes();
    if bytes.len() < 3 {
        return false;
    }
    let c = bytes[0];
    if c != b'-' && c != b'*' && c != b'_' {
        return false;
    }
    trimmed.bytes().all(|b| b == c)
}

fn heading_title(trimmed: &str) -> Option<&str> {
    if !trimmed.starts_with('#') {
        return None;
    }
    let level = trimmed.chars().take_while(|c| *c == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    // `#` is ASCII, so byte length equals char count.
    let after_hashes = trimmed.get(level..)?;
    after_hashes.strip_prefix(' ')
}

fn list_item(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim_start();
    let indent_len = line.len() - trimmed.len();
    let indent = &line[..indent_len];
    let body = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))?;
    Some((indent, body))
}

/// Apply inline `**bold**` and `` `code` ``; unclosed markers stay literal.
fn format_inline(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            if let Some(end) = find_close(&chars, i + 2, |c, j| {
                c[j] == '*' && j + 1 < c.len() && c[j + 1] == '*'
            }) {
                out.push_str(BOLD);
                for ch in &chars[i + 2..end] {
                    out.push(*ch);
                }
                out.push_str(RESET);
                i = end + 2;
                continue;
            }
        }
        if chars[i] == '`' {
            if let Some(end) = find_close(&chars, i + 1, |c, j| c[j] == '`') {
                out.push_str(CYAN);
                for ch in &chars[i + 1..end] {
                    out.push(*ch);
                }
                out.push_str(RESET);
                i = end + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn find_close(chars: &[char], start: usize, is_close: impl Fn(&[char], usize) -> bool) -> Option<usize> {
    let mut j = start;
    while j < chars.len() {
        if is_close(chars, j) {
            return Some(j);
        }
        j += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Default)]
    struct Capture {
        text: String,
        other: Vec<&'static str>,
    }

    impl Renderer for Capture {
        fn render(&mut self, event: AgentEvent) {
            match event {
                AgentEvent::TextDelta(s) => self.text.push_str(&s),
                AgentEvent::ThinkingDelta(_) => self.other.push("thinking"),
                AgentEvent::StepTools { .. } => self.other.push("step"),
                AgentEvent::ToolStart { .. } => self.other.push("tool_start"),
                AgentEvent::ToolEnd { .. } => self.other.push("tool_end"),
                AgentEvent::TurnDone { .. } => self.other.push("done"),
            }
        }
    }

    fn md(color: bool) -> MarkdownRenderer<Capture> {
        MarkdownRenderer::new(Capture::default(), color)
    }

    fn text(r: &MarkdownRenderer<Capture>) -> &str {
        &r.inner.text
    }

    #[test]
    fn headings_bullets_and_inline() {
        let mut r = md(true);
        r.render(AgentEvent::TextDelta(
            "## Hello\n- **bold** and `code`\n".into(),
        ));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::ZERO,
            rounds: 1,
            tool_calls: 0,
        });
        assert_eq!(
            text(&r),
            format!("{BOLD_CYAN}Hello{RESET}\n• {BOLD}bold{RESET} and {CYAN}code{RESET}\n")
        );
    }

    #[test]
    fn horizontal_rule() {
        let mut r = md(true);
        r.render(AgentEvent::TextDelta("---\n".into()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::ZERO,
            rounds: 1,
            tool_calls: 0,
        });
        assert_eq!(text(&r), format!("{DIM}{HR}{RESET}\n"));
    }

    #[test]
    fn fenced_code_skips_inline_and_headings() {
        let mut r = md(true);
        r.render(AgentEvent::TextDelta(
            "```rust\n**bold**\n# not a heading\n```\n".into(),
        ));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::ZERO,
            rounds: 1,
            tool_calls: 0,
        });
        let t = text(&r);
        assert!(t.contains(&format!("{DIM}```rust{RESET}\n")));
        assert!(t.contains(&format!("{DIM}  **bold**{RESET}\n")));
        assert!(t.contains(&format!("{DIM}  # not a heading{RESET}\n")));
        assert!(t.contains(&format!("{DIM}```{RESET}\n")));
        assert!(!t.contains(BOLD_CYAN));
        assert!(!t.contains(&format!("{BOLD}bold{RESET}")));
    }

    #[test]
    fn streaming_chunks_flush_on_turn_done() {
        let mut r = md(true);
        r.render(AgentEvent::TextDelta("**bo".into()));
        r.render(AgentEvent::TextDelta("ld** mid".into()));
        assert!(text(&r).is_empty(), "partial line stays buffered");
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::ZERO,
            rounds: 1,
            tool_calls: 0,
        });
        assert_eq!(text(&r), format!("{BOLD}bold{RESET} mid"));
        assert_eq!(r.inner.other, ["done"]);
    }

    #[test]
    fn flush_before_non_text_events() {
        let mut r = md(true);
        r.render(AgentEvent::TextDelta("# Title".into()));
        r.render(AgentEvent::StepTools { step: 1, count: 1 });
        assert_eq!(text(&r), format!("{BOLD_CYAN}Title{RESET}"));
        assert_eq!(r.inner.other, ["step"]);
    }

    #[test]
    fn utf8_safety() {
        let mut r = md(true);
        r.render(AgentEvent::TextDelta("**你好** and `世界`\n".into()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::ZERO,
            rounds: 1,
            tool_calls: 0,
        });
        assert_eq!(
            text(&r),
            format!("{BOLD}你好{RESET} and {CYAN}世界{RESET}\n")
        );
    }

    #[test]
    fn unclosed_markers_pass_through() {
        let mut r = md(true);
        r.render(AgentEvent::TextDelta("**open and `tick\n".into()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::ZERO,
            rounds: 1,
            tool_calls: 0,
        });
        assert_eq!(text(&r), "**open and `tick\n");
    }

    #[test]
    fn color_false_passthrough() {
        let mut r = md(false);
        let raw = "## Hello\n- **bold**\n```\n**x**\n```\n";
        r.render(AgentEvent::TextDelta(raw.into()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::ZERO,
            rounds: 1,
            tool_calls: 0,
        });
        assert_eq!(text(&r), raw);
    }

    #[test]
    fn indented_list_preserves_indent() {
        let mut r = md(true);
        r.render(AgentEvent::TextDelta("  * nested\n".into()));
        r.render(AgentEvent::TurnDone {
            elapsed: Duration::ZERO,
            rounds: 1,
            tool_calls: 0,
        });
        assert_eq!(text(&r), "  • nested\n");
    }
}

//! rustc-style text rendering of diagnostics.
//!
//! ```text
//! error[E0101]: invalid character '@'
//!  --> main.c:2:13
//!   |
//! 2 |     int x = @;
//!   |             ^ here
//!   = note: ...
//! ```
//!
//! Tabs in excerpts are shown as four spaces so underlines line up. A span that crosses a
//! line break is underlined up to the end of its first line. Column widths assume one
//! terminal cell per character.

use crate::{Diagnostic, Severity, SourceFile, Span};

const TAB_WIDTH: usize = 4;

/// Rendering options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderOptions {
    /// Emit ANSI colour escape sequences.
    pub color: bool,
}

struct Painter(bool);

impl Painter {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.0 && !text.is_empty() {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    fn severity(&self, s: Severity, text: &str) -> String {
        let code = match s {
            Severity::Error => "1;31",
            Severity::Warning => "1;33",
            Severity::Note => "1;32",
            Severity::Help => "1;36",
        };
        self.paint(code, text)
    }

    fn gutter(&self, text: &str) -> String {
        self.paint("1;34", text)
    }
}

/// One underline to draw on a source line.
struct Mark {
    line: usize,
    /// Display column (0-based) where the underline starts.
    col: usize,
    width: usize,
    primary: bool,
    text: String,
}

fn make_mark(file: &SourceFile, span: Span, primary: bool, text: &str) -> Mark {
    let (line, _) = file.line_col(span.start);
    let range = file.line_range(line).unwrap_or(0..0);
    let line_text = &file.text()[range.clone()];
    let start = (span.start as usize).clamp(range.start, range.end);
    let end = (span.end as usize).clamp(start, range.end);
    // Snap to character boundaries (the span may come from a stage that did not care).
    let snap = |mut o: usize| {
        while !file.text().is_char_boundary(o) {
            o -= 1;
        }
        o - range.start
    };
    let (s, e) = (snap(start), snap(end));
    Mark {
        line,
        col: display_width(&line_text[..s]),
        width: display_width(&line_text[s..e]).max(1),
        primary,
        text: text.to_string(),
    }
}

fn display_width(s: &str) -> usize {
    s.chars()
        .map(|c| if c == '\t' { TAB_WIDTH } else { 1 })
        .sum()
}

fn expand_tabs(s: &str) -> String {
    s.replace('\t', &" ".repeat(TAB_WIDTH))
}

/// Renders one diagnostic against `file`. The result ends with a newline and a blank line.
pub fn render(d: &Diagnostic, file: &SourceFile, options: &RenderOptions) -> String {
    let p = Painter(options.color);
    let mut marks = vec![make_mark(
        file,
        d.span,
        true,
        d.label.as_deref().unwrap_or(""),
    )];
    marks.extend(
        d.secondary
            .iter()
            .map(|l| make_mark(file, l.span, false, &l.message)),
    );
    // Stable: by line, then column; the primary mark wins ties because it was pushed first.
    marks.sort_by_key(|m| (m.line, m.col));

    let max_line = marks.iter().map(|m| m.line).max().unwrap_or(1);
    let w = max_line.to_string().len();
    let pad = " ".repeat(w);

    let head_code = d.code.map(|c| format!("[{c}]")).unwrap_or_default();
    let mut out = format!(
        "{}: {}\n",
        p.severity(d.severity, &format!("{}{}", d.severity, head_code)),
        d.message
    );

    let (pl, pc) = file.line_col(d.span.start);
    out.push_str(&format!(
        "{pad}{} {}:{}:{}\n",
        p.gutter("-->"),
        file.name(),
        pl,
        pc
    ));
    let bar = p.gutter("|");
    out.push_str(&format!("{pad} {bar}\n"));

    let mut prev_line: Option<usize> = None;
    let mut i = 0;
    while i < marks.len() {
        let line = marks[i].line;
        if let Some(prev) = prev_line {
            if line > prev + 1 {
                out.push_str(&format!("{}\n", p.gutter("...")));
            }
        }
        let text = expand_tabs(file.line_text(line).unwrap_or(""));
        out.push_str(&format!(
            "{} {bar} {text}\n",
            p.gutter(&format!("{line:>w$}"))
        ));
        while i < marks.len() && marks[i].line == line {
            let m = &marks[i];
            let ch = if m.primary { "^" } else { "-" };
            let under = ch.repeat(m.width);
            let under = if m.primary {
                p.severity(d.severity, &under)
            } else {
                p.gutter(&under)
            };
            let tail = if m.text.is_empty() {
                String::new()
            } else {
                format!(" {}", m.text)
            };
            out.push_str(&format!("{pad} {bar} {}{under}{tail}\n", " ".repeat(m.col)));
            i += 1;
        }
        prev_line = Some(line);
    }

    if !d.notes.is_empty() || !d.helps.is_empty() {
        out.push_str(&format!("{pad} {bar}\n"));
    }
    let eq = p.gutter("=");
    for n in &d.notes {
        out.push_str(&format!(
            "{pad} {eq} {}: {n}\n",
            p.severity(Severity::Note, "note")
        ));
    }
    for h in &d.helps {
        out.push_str(&format!(
            "{pad} {eq} {}: {h}\n",
            p.severity(Severity::Help, "help")
        ));
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> RenderOptions {
        RenderOptions::default()
    }

    #[test]
    fn renders_primary_with_code_label_and_notes() {
        let f = SourceFile::new("main.c", "int main() {\n    int x = @;\n}\n");
        let d = Diagnostic::error("invalid character '@'", Span::new(25, 26))
            .with_code("E0101")
            .with_label("here")
            .with_note("n1")
            .with_help("h1");
        let expected = "\
error[E0101]: invalid character '@'
 --> main.c:2:13
  |
2 |     int x = @;
  |             ^ here
  |
  = note: n1
  = help: h1

";
        assert_eq!(render(&d, &f, &plain()), expected);
    }

    #[test]
    fn secondary_labels_and_line_gap() {
        let f = SourceFile::new("a.c", "int a;\nx\ny\nz\nint a;\n");
        // primary on line 5 (`a` at offset 17), secondary on line 1 (`a` at 4)
        let d = Diagnostic::error("redefinition of 'a'", Span::new(17, 18))
            .with_secondary(Span::new(4, 5), "previous definition");
        let expected = "\
error: redefinition of 'a'
 --> a.c:5:5
  |
1 | int a;
  |     - previous definition
...
5 | int a;
  |     ^

";
        assert_eq!(render(&d, &f, &plain()), expected);
    }

    #[test]
    fn same_line_marks_each_get_a_row_and_gutter_width_grows() {
        let src = format!("{}a + b\n", "\n".repeat(9)); // line 10
        let f = SourceFile::new("w.c", src);
        let d =
            Diagnostic::warning("odd", Span::new(9, 10)).with_secondary(Span::new(13, 14), "rhs");
        let out = render(&d, &f, &plain());
        let expected = "\
warning: odd
  --> w.c:10:1
   |
10 | a + b
   | ^
   |     - rhs

";
        assert_eq!(out, expected);
    }

    #[test]
    fn tabs_zero_width_and_end_of_file() {
        let f = SourceFile::new("t.c", "\tfoo");
        let d = Diagnostic::error("e", Span::new(1, 4));
        let out = render(&d, &f, &plain());
        assert!(out.contains("1 |     foo\n"), "{out}");
        assert!(out.contains("  |     ^^^\n"), "{out}");
        // zero-width span at end of file still draws one caret
        let d = Diagnostic::error("eof", Span::new(4, 4));
        assert!(render(&d, &f, &plain()).contains("  |        ^\n"));
        // out-of-range span does not panic
        let d = Diagnostic::error("far", Span::new(100, 200));
        assert!(render(&d, &f, &plain()).contains("--> t.c:1:5"));
    }

    #[test]
    fn multi_line_span_underlines_first_line_only() {
        let f = SourceFile::new("m.c", "ab\ncd\n");
        let d = Diagnostic::error("e", Span::new(1, 5));
        let out = render(&d, &f, &plain());
        assert!(out.contains("1 | ab\n  |  ^\n"), "{out}");
    }

    #[test]
    fn non_ascii_text_aligns_by_character() {
        let f = SourceFile::new("u.c", "\"é\" @");
        let d = Diagnostic::error("e", Span::new(5, 6)); // '@' after 4 chars + space
        let out = render(&d, &f, &plain());
        assert!(out.contains("1 | \"é\" @\n  |     ^\n"), "{out}");
        assert!(out.contains("--> u.c:1:5"), "{out}");
    }

    #[test]
    fn span_inside_a_character_does_not_panic() {
        let f = SourceFile::new("u.c", "é");
        let d = Diagnostic::error("e", Span::new(1, 2));
        let _ = render(&d, &f, &plain());
    }

    #[test]
    fn colour_wraps_severity_in_ansi() {
        let f = SourceFile::new("a.c", "x");
        let d = Diagnostic::error("boom", Span::new(0, 1));
        let out = render(&d, &f, &RenderOptions { color: true });
        assert!(out.starts_with("\x1b[1;31merror\x1b[0m: boom\n"), "{out:?}");
        assert!(!render(&d, &f, &plain()).contains('\x1b'));
    }
}

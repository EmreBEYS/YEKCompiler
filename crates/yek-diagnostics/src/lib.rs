//! Source spans, severity levels and diagnostic rendering shared by all stages. (Sprints 00-03, 00-05)
//!
//! - [`Span`]: a byte range into one source text (Sprint 00-03).
//! - [`SourceFile`]: a named source text with a line index, mapping offsets to line/column.
//! - [`Diagnostic`], [`Severity`], [`Label`]: what went wrong and where.
//! - [`DiagnosticSink`]: collects diagnostics from a stage and counts errors.
//! - [`render`] / [`RenderOptions`]: rustc-style text output with source excerpts.
//!
//! The crate has no dependencies. Stages build [`Diagnostic`]s; only the driver decides
//! where and how they are printed.

mod diagnostic;
mod render;
mod sink;
mod source;

pub use diagnostic::{Diagnostic, Label, Severity};
pub use render::{render, RenderOptions};
pub use sink::DiagnosticSink;
pub use source::SourceFile;

/// A half-open byte range `start..end` into one source text.
///
/// Offsets are `u32`, so a single source file is limited to 4 GiB. A span does not
/// carry a file id; the multi-file source map arrives with the preprocessor (Sprint 00-30).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    /// Offset of the first byte.
    pub start: u32,
    /// Offset one past the last byte.
    pub end: u32,
}

impl Span {
    /// Creates a span. Panics if `start > end`.
    pub fn new(start: u32, end: u32) -> Span {
        assert!(start <= end, "invalid span {start}..{end}");
        Span { start, end }
    }

    /// Length in bytes.
    pub fn len(self) -> u32 {
        self.end - self.start
    }

    /// True if the span covers no bytes.
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Smallest span covering both `self` and `other`.
    pub fn merge(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    /// The text this span covers, or `None` if it is out of range or splits a UTF-8 character.
    pub fn slice(self, source: &str) -> Option<&str> {
        source.get(self.start as usize..self.end as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        let s = Span::new(2, 5);
        assert_eq!(s.len(), 3);
        assert!(!s.is_empty());
        assert!(Span::new(4, 4).is_empty());
    }

    #[test]
    fn merge_covers_both() {
        assert_eq!(Span::new(2, 5).merge(Span::new(8, 9)), Span::new(2, 9));
        assert_eq!(Span::new(8, 9).merge(Span::new(2, 5)), Span::new(2, 9));
    }

    #[test]
    fn slice_checks_bounds_and_utf8() {
        assert_eq!(Span::new(1, 3).slice("abcd"), Some("bc"));
        assert_eq!(Span::new(1, 9).slice("abcd"), None);
        assert_eq!(Span::new(0, 1).slice("é"), None);
    }

    #[test]
    #[should_panic(expected = "invalid span")]
    fn reversed_span_panics() {
        let _ = Span::new(5, 2);
    }
}

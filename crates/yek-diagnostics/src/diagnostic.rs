//! Diagnostic data types.

use crate::Span;
use std::fmt;

/// How serious a diagnostic is. Ordered: `Help < Note < Warning < Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// A suggestion attached to another diagnostic.
    Help,
    /// Extra information attached to another diagnostic.
    Note,
    /// Suspicious but valid input; compilation continues and succeeds.
    Warning,
    /// Invalid or unsupported input; compilation cannot succeed.
    Error,
}

impl Severity {
    /// Lower-case name as printed (`error`, `warning`, `note`, `help`).
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Help => "help",
            Severity::Note => "note",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A secondary location with an explanation, e.g. "previous declaration was here".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// The code this label points at.
    pub span: Span,
    /// What to say about it.
    pub message: String,
}

/// One problem report: severity, optional stable code, message and locations.
///
/// Build with [`Diagnostic::error`] / [`warning`](Diagnostic::warning) and the `with_*` methods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Severity.
    pub severity: Severity,
    /// Stable identifier such as `E0101`, listed in `docs/diagnostics.md`.
    pub code: Option<&'static str>,
    /// One-line summary, starting lower-case and without a trailing period.
    pub message: String,
    /// Primary location; shown as `file:line:col` and underlined with `^`.
    pub span: Span,
    /// Optional text printed next to the primary underline.
    pub label: Option<String>,
    /// Additional locations, underlined with `-`.
    pub secondary: Vec<Label>,
    /// `= note:` lines.
    pub notes: Vec<String>,
    /// `= help:` lines.
    pub helps: Vec<String>,
}

impl Diagnostic {
    /// A diagnostic of the given severity.
    pub fn new(severity: Severity, message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic {
            severity,
            code: None,
            message: message.into(),
            span,
            label: None,
            secondary: Vec::new(),
            notes: Vec::new(),
            helps: Vec::new(),
        }
    }

    /// An error at `span`.
    pub fn error(message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic::new(Severity::Error, message, span)
    }

    /// A warning at `span`.
    pub fn warning(message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic::new(Severity::Warning, message, span)
    }

    /// Sets the stable code.
    pub fn with_code(mut self, code: &'static str) -> Diagnostic {
        self.code = Some(code);
        self
    }

    /// Sets the text shown next to the primary underline.
    pub fn with_label(mut self, text: impl Into<String>) -> Diagnostic {
        self.label = Some(text.into());
        self
    }

    /// Adds a secondary location.
    pub fn with_secondary(mut self, span: Span, message: impl Into<String>) -> Diagnostic {
        self.secondary.push(Label {
            span,
            message: message.into(),
        });
        self
    }

    /// Adds a `note:` line.
    pub fn with_note(mut self, note: impl Into<String>) -> Diagnostic {
        self.notes.push(note.into());
        self
    }

    /// Adds a `help:` line.
    pub fn with_help(mut self, help: impl Into<String>) -> Diagnostic {
        self.helps.push(help.into());
        self
    }

    /// True for [`Severity::Error`].
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_order_and_names() {
        assert!(Severity::Help < Severity::Note);
        assert!(Severity::Note < Severity::Warning);
        assert!(Severity::Warning < Severity::Error);
        assert_eq!(Severity::Error.to_string(), "error");
        assert_eq!(Severity::Warning.as_str(), "warning");
    }

    #[test]
    fn builder_fills_fields() {
        let d = Diagnostic::error("boom", Span::new(1, 2))
            .with_code("E9999")
            .with_label("here")
            .with_secondary(Span::new(5, 6), "also")
            .with_note("n")
            .with_help("h");
        assert!(d.is_error());
        assert_eq!(d.code, Some("E9999"));
        assert_eq!(d.label.as_deref(), Some("here"));
        assert_eq!(d.secondary.len(), 1);
        assert_eq!((d.notes.len(), d.helps.len()), (1, 1));
        assert!(!Diagnostic::warning("w", Span::default()).is_error());
    }
}

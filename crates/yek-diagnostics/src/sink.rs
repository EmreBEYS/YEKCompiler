//! Collecting diagnostics.

use crate::{render, Diagnostic, RenderOptions, Severity, SourceFile};

/// Collects the diagnostics one compilation produces, in emission order.
#[derive(Debug, Default, Clone)]
pub struct DiagnosticSink {
    diagnostics: Vec<Diagnostic>,
}

impl DiagnosticSink {
    /// An empty sink.
    pub fn new() -> DiagnosticSink {
        DiagnosticSink::default()
    }

    /// Records a diagnostic.
    pub fn emit(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    /// Records several diagnostics.
    pub fn extend(&mut self, diagnostics: impl IntoIterator<Item = Diagnostic>) {
        self.diagnostics.extend(diagnostics);
    }

    /// All diagnostics so far.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Consumes the sink.
    pub fn into_vec(self) -> Vec<Diagnostic> {
        self.diagnostics
    }

    /// True if nothing was emitted.
    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }

    fn count(&self, severity: Severity) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count()
    }

    /// Number of errors.
    pub fn error_count(&self) -> usize {
        self.count(Severity::Error)
    }

    /// Number of warnings.
    pub fn warning_count(&self) -> usize {
        self.count(Severity::Warning)
    }

    /// True if at least one error was emitted; the driver must then not produce output.
    pub fn has_errors(&self) -> bool {
        self.error_count() > 0
    }

    /// Renders every diagnostic against `file`, in emission order.
    pub fn render(&self, file: &SourceFile, options: &RenderOptions) -> String {
        self.diagnostics
            .iter()
            .map(|d| render(d, file, options))
            .collect()
    }

    /// Closing line such as `error: aborting due to 2 errors; 1 warning emitted`.
    /// `None` when there is nothing to summarise.
    pub fn summary(&self) -> Option<String> {
        let (e, w) = (self.error_count(), self.warning_count());
        let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        match (e, w) {
            (0, 0) => None,
            (0, w) => Some(format!("warning: {} emitted", plural(w, "warning"))),
            (e, 0) => Some(format!("error: aborting due to {}", plural(e, "error"))),
            (e, w) => Some(format!(
                "error: aborting due to {}; {} emitted",
                plural(e, "error"),
                plural(w, "warning")
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Span;

    fn sp() -> Span {
        Span::new(0, 1)
    }

    #[test]
    fn counts_and_summary() {
        let mut s = DiagnosticSink::new();
        assert!(s.is_empty() && !s.has_errors());
        assert_eq!(s.summary(), None);
        s.emit(Diagnostic::warning("w", sp()));
        assert_eq!(s.summary().unwrap(), "warning: 1 warning emitted");
        s.emit(Diagnostic::error("e", sp()));
        assert!(s.has_errors());
        assert_eq!(
            s.summary().unwrap(),
            "error: aborting due to 1 error; 1 warning emitted"
        );
        s.emit(Diagnostic::error("e2", sp()));
        s.emit(Diagnostic::warning("w2", sp()));
        assert_eq!(
            s.summary().unwrap(),
            "error: aborting due to 2 errors; 2 warnings emitted"
        );
        assert_eq!((s.error_count(), s.warning_count()), (2, 2));
        assert_eq!(s.diagnostics().len(), 4);
    }

    #[test]
    fn errors_only_summary_and_render_order() {
        let mut s = DiagnosticSink::new();
        s.extend([
            Diagnostic::error("first", sp()),
            Diagnostic::error("second", sp()),
        ]);
        assert_eq!(s.summary().unwrap(), "error: aborting due to 2 errors");
        let file = SourceFile::new("a.c", "x");
        let out = s.render(&file, &RenderOptions::default());
        assert!(out.find("first").unwrap() < out.find("second").unwrap());
        assert_eq!(s.into_vec().len(), 2);
    }
}

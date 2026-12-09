//! Lexical errors.
//!
//! A [`LexError`] is a kind plus the span of the offending token. Convert it with
//! [`LexError::to_diagnostic`] (Sprint 00-05) to render it with source lines; the stable
//! codes (`E01xx`) are listed in `docs/diagnostics.md`.

use std::fmt;
use yek_diagnostics::{Diagnostic, Span};

/// What went wrong while lexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LexErrorKind {
    /// A byte that cannot start any token (`@`, `$`, a lone `\`, a control character).
    InvalidCharacter(char),
    /// A construct that `docs/c-subset.md` marks `OUT`; `feature` is its row id.
    Unsupported {
        /// Feature id such as `LEX-09`.
        feature: &'static str,
        /// Short description of the construct.
        what: &'static str,
    },
    /// `/*` without a closing `*/`.
    UnterminatedComment,
    /// String literal not closed before the end of the line or input.
    UnterminatedString,
    /// Character constant not closed before the end of the line or input.
    UnterminatedChar,
    /// `''`.
    EmptyCharConst,
    /// `'ab'` (implementation-defined in C17, rejected by yekc).
    MultiCharConst,
    /// `\q`: not one of the simple escapes.
    InvalidEscape(char),
    /// `\x` with no hexadecimal digit after it.
    HexEscapeWithoutDigits,
    /// Octal or hexadecimal escape whose value does not fit in a byte.
    EscapeOutOfRange,
    /// Integer constant larger than `u64::MAX`.
    IntegerOverflow,
    /// `0x` with no digits.
    MissingHexDigits,
    /// A digit that is not valid in the radix, e.g. `08`.
    InvalidDigit(char),
    /// Suffix other than `u`, `l`, `ll` combinations (`lL` and `123abc` are rejected).
    InvalidIntSuffix,
    /// Source text larger than a `u32` span can address.
    SourceTooLarge,
}

impl LexErrorKind {
    /// Stable diagnostic code, unique per variant (`docs/diagnostics.md`).
    pub fn code(&self) -> &'static str {
        use LexErrorKind::*;
        match self {
            InvalidCharacter(_) => "E0101",
            Unsupported { .. } => "E0102",
            UnterminatedComment => "E0103",
            UnterminatedString => "E0104",
            UnterminatedChar => "E0105",
            EmptyCharConst => "E0106",
            MultiCharConst => "E0107",
            InvalidEscape(_) => "E0108",
            HexEscapeWithoutDigits => "E0109",
            EscapeOutOfRange => "E0110",
            IntegerOverflow => "E0111",
            MissingHexDigits => "E0112",
            InvalidDigit(_) => "E0113",
            InvalidIntSuffix => "E0114",
            SourceTooLarge => "E0115",
        }
    }

    /// Short text for the underline, or `None` when the message says it all.
    fn label(&self) -> Option<&'static str> {
        use LexErrorKind::*;
        match self {
            InvalidCharacter(_) => Some("not part of any C token"),
            Unsupported { .. } => Some("unsupported"),
            UnterminatedComment => Some("comment starts here"),
            UnterminatedString => Some("string starts here"),
            UnterminatedChar => Some("constant starts here"),
            InvalidEscape(_) | HexEscapeWithoutDigits | EscapeOutOfRange => Some("in this literal"),
            _ => None,
        }
    }

    /// Optional `help:` suggestion.
    fn help(&self) -> Option<&'static str> {
        use LexErrorKind::*;
        match self {
            UnterminatedComment => Some("add the closing `*/`"),
            UnterminatedString => Some("add the closing `\"` before the end of the line"),
            UnterminatedChar => Some("add the closing `'` before the end of the line"),
            MultiCharConst => Some("use a string literal for more than one character"),
            InvalidIntSuffix => Some(
                "valid suffixes are u, l, ul, lu, ll, ull, llu (any case, but `lL` is invalid)",
            ),
            InvalidDigit(_) => Some("a leading 0 makes the constant octal; use digits 0-7"),
            _ => None,
        }
    }
}

impl LexError {
    /// Turns the error into a renderable [`Diagnostic`] (severity `error`, with its code).
    pub fn to_diagnostic(&self) -> Diagnostic {
        let mut d = Diagnostic::error(self.kind.to_string(), self.span).with_code(self.kind.code());
        if let Some(l) = self.kind.label() {
            d = d.with_label(l);
        }
        if let Some(h) = self.kind.help() {
            d = d.with_help(h);
        }
        d
    }
}

impl From<&LexError> for Diagnostic {
    fn from(e: &LexError) -> Diagnostic {
        e.to_diagnostic()
    }
}

impl fmt::Display for LexErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use LexErrorKind::*;
        match *self {
            InvalidCharacter(c) => write!(f, "invalid character {c:?}"),
            Unsupported { feature, what } => write!(
                f,
                "{what} is not supported by yekc (see docs/c-subset.md, {feature})"
            ),
            UnterminatedComment => f.write_str("unterminated /* comment"),
            UnterminatedString => f.write_str("unterminated string literal"),
            UnterminatedChar => f.write_str("unterminated character constant"),
            EmptyCharConst => f.write_str("empty character constant"),
            MultiCharConst => f.write_str("multi-character constant is not supported"),
            InvalidEscape(c) => write!(f, "unknown escape sequence '\\{c}'"),
            HexEscapeWithoutDigits => f.write_str("\\x used with no following hex digits"),
            EscapeOutOfRange => f.write_str("escape sequence value does not fit in a byte"),
            IntegerOverflow => f.write_str("integer constant is too large"),
            MissingHexDigits => f.write_str("hexadecimal constant has no digits"),
            InvalidDigit(c) => write!(f, "invalid digit '{c}' in octal constant"),
            InvalidIntSuffix => f.write_str("invalid suffix on integer constant"),
            SourceTooLarge => f.write_str("source file is larger than 4 GiB"),
        }
    }
}

impl std::error::Error for LexErrorKind {}

/// A lexical error and where it happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LexError {
    /// The error.
    pub kind: LexErrorKind,
    /// The offending token (or the unterminated construct up to where scanning stopped).
    pub span: Span,
}

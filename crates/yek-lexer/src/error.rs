//! Lexical errors.
//!
//! Rendering with source lines and severity levels is Sprint 00-05; until then a
//! [`LexError`] is a kind plus the span of the offending token.

use std::fmt;
use yek_diagnostics::Span;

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

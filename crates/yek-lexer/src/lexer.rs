//! The lexer: source text -> tokens (Sprint 00-04).

use crate::literal::{decode_char, decode_int, decode_string, splice_len};
use crate::{LexError, LexErrorKind, Punct, Token, TokenKind};
use yek_diagnostics::Span;

/// Result of lexing a whole source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed {
    /// All tokens, ending with exactly one [`TokenKind::Eof`].
    pub tokens: Vec<Token>,
    /// Lexical errors in source order. Empty for valid input.
    pub errors: Vec<LexError>,
}

/// Lexes `source` completely.
///
/// The lexer never fails outright: a defective construct yields an error in
/// [`Lexed::errors`] and, so the parser can keep going, either a token of the intended kind
/// (e.g. an unterminated string) or a [`TokenKind::Error`] token.
pub fn lex(source: &str) -> Lexed {
    let mut lexer = Lexer::new(source);
    let mut tokens = Vec::new();
    loop {
        let t = lexer.next_token();
        let eof = t.kind == TokenKind::Eof;
        tokens.push(t);
        if eof {
            break;
        }
    }
    Lexed {
        tokens,
        errors: lexer.into_errors(),
    }
}

/// An incremental lexer over one source text.
///
/// Implements LEX-01 .. LEX-05: keywords and identifiers, integer constants, character
/// constants and string literals, punctuators (maximal munch), comments and
/// backslash-newline line splicing. Splices are handled by looking *through* them, so no
/// copy of the source is made and every span points into the original text.
#[derive(Debug, Clone)]
pub struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    errors: Vec<LexError>,
    done: bool,
}

impl<'a> Lexer<'a> {
    /// Creates a lexer positioned at the start of `source`.
    pub fn new(source: &'a str) -> Lexer<'a> {
        let mut errors = Vec::new();
        let mut done = false;
        if u32::try_from(source.len()).is_err() {
            errors.push(LexError {
                kind: LexErrorKind::SourceTooLarge,
                span: Span::default(),
            });
            done = true;
        }
        Lexer {
            src: source,
            bytes: source.as_bytes(),
            pos: 0,
            errors,
            done,
        }
    }

    /// Errors found so far.
    pub fn errors(&self) -> &[LexError] {
        &self.errors
    }

    /// Consumes the lexer and returns its errors.
    pub fn into_errors(self) -> Vec<LexError> {
        self.errors
    }

    /// Next token. After the end of input this keeps returning [`TokenKind::Eof`].
    pub fn next_token(&mut self) -> Token {
        if self.done {
            return self.eof();
        }
        self.skip_trivia();
        let start = self.pos;
        let Some(c) = self.peek() else {
            self.done = true;
            return self.eof();
        };
        let kind = match c {
            b'A'..=b'Z' | b'a'..=b'z' | b'_' => self.ident_or_prefixed_literal(),
            b'0'..=b'9' => self.number(),
            b'.' if matches!(self.peek_nth(1), Some(b'0'..=b'9')) => self.number(),
            b'\'' => self.quoted(b'\''),
            b'"' => self.quoted(b'"'),
            _ => self.punct_or_invalid(),
        };
        self.token(kind, start)
    }

    // ---- cursor that looks through line splices --------------------------------------

    /// Position after skipping any splices at `p`.
    fn norm(&self, mut p: usize) -> usize {
        loop {
            let n = splice_len(self.bytes, p);
            if n == 0 {
                return p;
            }
            p += n;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.peek_nth(0)
    }

    /// The `n`-th logical byte ahead (splices do not count).
    fn peek_nth(&self, n: usize) -> Option<u8> {
        let mut p = self.norm(self.pos);
        for _ in 0..n {
            if p >= self.bytes.len() {
                return None;
            }
            p = self.norm(p + 1);
        }
        self.bytes.get(p).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        self.pos = self.norm(self.pos);
        let c = *self.bytes.get(self.pos)?;
        self.pos += 1;
        Some(c)
    }

    /// Consumes one whole UTF-8 character (used only for error recovery).
    fn bump_char(&mut self) -> Option<char> {
        self.pos = self.norm(self.pos);
        let c = self.src.get(self.pos..)?.chars().next()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    // ---- helpers ---------------------------------------------------------------------

    /// Offsets are checked in `new`, so they fit in `u32`.
    fn span(start: usize, end: usize) -> Span {
        Span::new(start as u32, end as u32)
    }

    fn eof(&self) -> Token {
        let end = self.src.len().min(u32::MAX as usize);
        Token::new(TokenKind::Eof, Self::span(end, end))
    }

    fn token(&self, kind: TokenKind, start: usize) -> Token {
        Token::new(kind, Self::span(start, self.pos))
    }

    fn error(&mut self, kind: LexErrorKind, start: usize) {
        self.errors.push(LexError {
            kind,
            span: Self::span(start, self.pos),
        });
    }

    // ---- whitespace and comments (LEX-05) --------------------------------------------

    fn skip_trivia(&mut self) {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) => {
                    self.bump();
                }
                Some(b'/') if self.peek_nth(1) == Some(b'/') => {
                    // Line comment: up to, not including, the newline.
                    while !matches!(self.peek(), None | Some(b'\n')) {
                        self.bump();
                    }
                }
                Some(b'/') if self.peek_nth(1) == Some(b'*') => {
                    let start = self.pos;
                    self.bump();
                    self.bump();
                    let mut closed = false;
                    while let Some(c) = self.bump() {
                        if c == b'*' && self.peek() == Some(b'/') {
                            self.bump();
                            closed = true;
                            break;
                        }
                    }
                    if !closed {
                        self.error(LexErrorKind::UnterminatedComment, start);
                    }
                }
                _ => return,
            }
        }
    }

    // ---- identifiers and keywords (LEX-01) -------------------------------------------

    fn ident_or_prefixed_literal(&mut self) -> TokenKind {
        let start = self.pos;
        // `L'x'`, `u"x"`, `U"x"`, `u8"x"` are OUT (LEX-08). Detect them so the user sees
        // "unsupported" rather than an identifier followed by a string.
        let prefix_len = match (self.peek(), self.peek_nth(1), self.peek_nth(2)) {
            (Some(b'L' | b'u' | b'U'), Some(b'\'' | b'"'), _) => 1,
            (Some(b'u'), Some(b'8'), Some(b'"')) => 2,
            _ => 0,
        };
        if prefix_len > 0 {
            for _ in 0..prefix_len {
                self.bump();
            }
            let quote = self.peek().unwrap_or(b'"');
            self.quoted(quote);
            self.error(
                LexErrorKind::Unsupported {
                    feature: "LEX-08",
                    what: "a wide, UTF-16, UTF-32 or UTF-8 prefixed literal",
                },
                start,
            );
            return TokenKind::Error;
        }

        let mut ident = String::new();
        while let Some(c @ (b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_')) = self.peek() {
            ident.push(c as char);
            self.bump();
        }
        // A non-ASCII letter directly after an identifier is LEX-08, reported by the
        // invalid-character path on the next token.
        TokenKind::from_ident(&ident)
    }

    // ---- integer constants (LEX-02) --------------------------------------------------

    /// Scans a "preprocessing number" (ISO 6.4.8): a digit or `.digit`, then any run of
    /// letters, digits, `_`, `.` and `e+ e- E+ E- p+ p- P+ P-`. Whether it is a valid integer
    /// constant is decided afterwards, so `123abc` is one bad token, not `123` and `abc`.
    fn number(&mut self) -> TokenKind {
        let start = self.pos;
        let mut text = String::new();
        while let Some(c) = self.peek() {
            let continues = match c {
                b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'.' => true,
                b'+' | b'-' => matches!(text.as_bytes().last(), Some(b'e' | b'E' | b'p' | b'P')),
                _ => false,
            };
            if !continues {
                break;
            }
            text.push(c as char);
            self.bump();
        }

        let hex = text.starts_with("0x") || text.starts_with("0X");
        let is_float = text.contains('.')
            || if hex {
                text.contains(['p', 'P'])
            } else {
                text.contains(['e', 'E'])
            };
        if is_float {
            self.error(
                LexErrorKind::Unsupported {
                    feature: "LEX-09",
                    what: "a floating constant",
                },
                start,
            );
            return TokenKind::Error;
        }
        if let Err(kind) = decode_int(&text) {
            self.error(kind, start);
        }
        TokenKind::IntConst
    }

    // ---- character constants and string literals (LEX-03) ----------------------------

    /// Scans a quoted literal whose opening quote is next. The literal ends at the matching
    /// quote; a newline or end of input first makes it unterminated.
    fn quoted(&mut self, quote: u8) -> TokenKind {
        let start = self.pos;
        self.bump(); // opening quote
        let mut closed = false;
        while let Some(c) = self.peek() {
            if c == b'\n' {
                break;
            }
            self.bump();
            if c == quote {
                closed = true;
                break;
            }
            if c == b'\\' && !matches!(self.peek(), None | Some(b'\n')) {
                self.bump(); // the escaped byte, so `\"` does not close the literal
            }
        }
        let kind = if quote == b'"' {
            TokenKind::StringLiteral
        } else {
            TokenKind::CharConst
        };
        if !closed {
            let e = if quote == b'"' {
                LexErrorKind::UnterminatedString
            } else {
                LexErrorKind::UnterminatedChar
            };
            self.error(e, start);
            return kind;
        }
        let text = &self.src[start..self.pos];
        let result = if quote == b'"' {
            decode_string(text).map(drop)
        } else {
            decode_char(text).map(drop)
        };
        if let Err(e) = result {
            self.error(e, start);
        }
        kind
    }

    // ---- punctuators (LEX-04) and everything else -------------------------------------

    fn punct_or_invalid(&mut self) -> TokenKind {
        let start = self.pos;
        // Longest punctuator is 3 bytes. Collect up to 3 logical ASCII bytes.
        let mut window = String::with_capacity(3);
        for n in 0..3 {
            match self.peek_nth(n) {
                Some(c) if c.is_ascii() => window.push(c as char),
                _ => break,
            }
        }
        if let Some((p, len)) = Punct::match_prefix(&window) {
            for _ in 0..len {
                self.bump();
            }
            return TokenKind::Punct(p);
        }

        let c = self.bump_char().unwrap_or_else(|| {
            // Not on a character boundary (cannot happen for well-formed scanning); still
            // make progress so the lexer can never loop forever.
            self.pos = (self.pos + 1).min(self.bytes.len());
            '\u{fffd}'
        });
        if c.is_ascii() {
            self.error(LexErrorKind::InvalidCharacter(c), start);
        } else {
            self.error(
                LexErrorKind::Unsupported {
                    feature: "LEX-08",
                    what: "a non-ASCII character outside string literals",
                },
                start,
            );
        }
        TokenKind::Error
    }
}

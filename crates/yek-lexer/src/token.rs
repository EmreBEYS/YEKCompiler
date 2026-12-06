//! The token type.

use crate::{Keyword, Punct};
use yek_diagnostics::Span;

/// What a token is.
///
/// Token classes `IDENT`, `INT_CONST`, `CHAR_CONST` and `STRING_LITERAL` are the ones the
/// grammar names. Their *values* (integer value, unescaped string bytes) are not stored
/// here: the token carries only a [`Span`], and the decoders in [`crate::literal`] turn
/// literal text into values on demand. This keeps `Token` small and `Copy`, and makes the source text the
/// single owner of every spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// An identifier that is not a keyword.
    Ident,
    /// A keyword (supported or not; see [`Keyword::is_supported`]).
    Keyword(Keyword),
    /// An integer constant such as `42`, `0x2Au`, `017L`.
    IntConst,
    /// A character constant such as `'a'` or `'\n'`.
    CharConst,
    /// One string literal (adjacent literals are concatenated later, LEX-06).
    StringLiteral,
    /// A punctuator.
    Punct(Punct),
    /// End of input. Its span is the empty range at the end of the source.
    Eof,
    /// Text that is not a valid token (stray character, floating constant, prefixed literal).
    /// The matching [`crate::LexError`] says why; the parser should skip or stop here.
    Error,
}

impl TokenKind {
    /// Name of the grammar token class (`docs/grammar.md`), or `None` for keywords,
    /// punctuators, end of input and error tokens.
    pub fn class_name(self) -> Option<&'static str> {
        match self {
            TokenKind::Ident => Some("IDENT"),
            TokenKind::IntConst => Some("INT_CONST"),
            TokenKind::CharConst => Some("CHAR_CONST"),
            TokenKind::StringLiteral => Some("STRING_LITERAL"),
            TokenKind::Keyword(_) | TokenKind::Punct(_) | TokenKind::Eof | TokenKind::Error => None,
        }
    }

    /// Classifies an identifier-shaped spelling as keyword or identifier.
    pub fn from_ident(s: &str) -> TokenKind {
        match Keyword::from_ident(s) {
            Some(k) => TokenKind::Keyword(k),
            None => TokenKind::Ident,
        }
    }
}

/// A token: its kind and where it is in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Token {
    /// Classification.
    pub kind: TokenKind,
    /// Byte range in the source text.
    pub span: Span,
}

impl Token {
    /// Creates a token.
    pub fn new(kind: TokenKind, span: Span) -> Token {
        Token { kind, span }
    }

    /// The token's source text, or `None` if `source` is not the text it was lexed from.
    pub fn text(self, source: &str) -> Option<&str> {
        self.span.slice(source)
    }

    /// True if this token is the given punctuator.
    pub fn is_punct(self, p: Punct) -> bool {
        self.kind == TokenKind::Punct(p)
    }

    /// True if this token is the given keyword.
    pub fn is_keyword(self, k: Keyword) -> bool {
        self.kind == TokenKind::Keyword(k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_identifiers() {
        assert_eq!(
            TokenKind::from_ident("while"),
            TokenKind::Keyword(Keyword::While)
        );
        assert_eq!(TokenKind::from_ident("whilex"), TokenKind::Ident);
    }

    #[test]
    fn token_text_and_predicates() {
        let src = "return x;";
        let t = Token::new(TokenKind::Keyword(Keyword::Return), Span::new(0, 6));
        assert_eq!(t.text(src), Some("return"));
        assert!(t.is_keyword(Keyword::Return) && !t.is_punct(Punct::Semi));
        let semi = Token::new(TokenKind::Punct(Punct::Semi), Span::new(8, 9));
        assert!(semi.is_punct(Punct::Semi));
        assert_eq!(semi.text("short"), None);
    }

    #[test]
    fn class_names() {
        assert_eq!(TokenKind::Ident.class_name(), Some("IDENT"));
        assert_eq!(
            TokenKind::StringLiteral.class_name(),
            Some("STRING_LITERAL")
        );
        assert_eq!(TokenKind::Eof.class_name(), None);
        assert_eq!(TokenKind::Punct(Punct::Comma).class_name(), None);
    }

    #[test]
    fn token_is_small_and_copy() {
        fn is_copy<T: Copy>() {}
        is_copy::<Token>();
        assert!(std::mem::size_of::<Token>() <= 16);
    }
}

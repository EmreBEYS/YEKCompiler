//! Token definitions and the lexer. (Sprints 00-03, 00-04)
//!
//! Sprint 00-03 defines the *token system*: what a token is, the keyword and punctuator
//! tables, and how identifiers and punctuators are classified. Sprint 00-04 adds the
//! lexer proper ([`lex`], [`Lexer`]) and the literal decoders in [`literal`].
//!
//! The vocabulary is derived from `docs/grammar.md` and `docs/c-subset.md`; the integration
//! test `tests/grammar_tokens.rs` keeps them in sync.

mod error;
mod keyword;
mod lexer;
pub mod literal;
mod punct;
mod token;

pub use error::{LexError, LexErrorKind};
pub use keyword::Keyword;
pub use lexer::{lex, Lexed, Lexer};
pub use punct::Punct;
pub use token::{Token, TokenKind};

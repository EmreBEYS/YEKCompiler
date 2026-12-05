//! Token definitions and the lexer. (Sprints 00-03, 00-04)
//!
//! Sprint 00-03 defines the *token system*: what a token is, the keyword and punctuator
//! tables, and how identifiers and punctuators are classified. Turning text into tokens
//! (the lexer proper) is Sprint 00-04.
//!
//! The vocabulary is derived from `docs/grammar.md` and `docs/c-subset.md`; the integration
//! test `tests/grammar_tokens.rs` keeps them in sync.

mod keyword;
mod punct;
mod token;

pub use keyword::Keyword;
pub use punct::Punct;
pub use token::{Token, TokenKind};

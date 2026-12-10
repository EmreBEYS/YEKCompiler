//! Abstract syntax tree data structures. (Sprint 00-06)
//!
//! The tree mirrors the grammar in `docs/grammar.md` and carries a [`Span`] on every node, so later
//! stages can report errors at the right place. It holds syntax only: no types, no symbol
//! resolution (those are added by `yek-sema`).
//!
//! - [`expr`]: expressions and their operators.
//! - [`stmt`]: statements and blocks.
//! - [`decl`]: declarations, declarators, struct/enum specifiers, function definitions.
//! - [`visit`]: a read-only [`Visitor`] with `walk_*` functions.
//! - [`dump`]: a compact S-expression text form used by tests and debugging.

pub mod decl;
pub mod dump;
pub mod expr;
pub mod stmt;
pub mod visit;

pub use decl::*;
pub use expr::*;
pub use stmt::*;
pub use visit::Visitor;
pub use yek_diagnostics::Span;

/// An identifier with its source location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    /// The identifier text.
    pub name: String,
    /// Where it appears.
    pub span: Span,
}

impl Ident {
    /// Creates an identifier.
    pub fn new(name: impl Into<String>, span: Span) -> Ident {
        Ident {
            name: name.into(),
            span,
        }
    }
}

/// A whole source file: the root of the tree (`translation_unit`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TranslationUnit {
    /// Top-level items in source order.
    pub items: Vec<ExternalDecl>,
    /// The whole file.
    pub span: Span,
}

/// `external_declaration`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExternalDecl {
    /// A function definition (with a body).
    Function(FunctionDef),
    /// Any other declaration (variable, prototype, typedef, struct, enum).
    Declaration(Declaration),
}

impl ExternalDecl {
    /// Source location of the item.
    pub fn span(&self) -> Span {
        match self {
            ExternalDecl::Function(f) => f.span,
            ExternalDecl::Declaration(d) => d.span,
        }
    }
}

//! Statements and blocks.

use crate::decl::Declaration;
use crate::expr::Expr;
use crate::Span;

/// A statement node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stmt {
    /// What kind of statement this is.
    pub kind: StmtKind,
    /// The source text it covers.
    pub span: Span,
}

impl Stmt {
    /// Creates a statement.
    pub fn new(kind: StmtKind, span: Span) -> Stmt {
        Stmt { kind, span }
    }
}

/// The shape of a statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StmtKind {
    /// `{ ... }`
    Compound(Block),
    /// `expr;` or the null statement `;` (`None`).
    Expr(Option<Expr>),
    /// `if (cond) then [else otherwise]`. A dangling `else` belongs to the nearest `if`.
    If {
        /// Condition.
        cond: Expr,
        /// Statement run when true.
        then: Box<Stmt>,
        /// Statement run when false.
        otherwise: Option<Box<Stmt>>,
    },
    /// `while (cond) body`
    While {
        /// Condition, tested before each iteration.
        cond: Expr,
        /// Loop body.
        body: Box<Stmt>,
    },
    /// `do body while (cond);`
    DoWhile {
        /// Loop body.
        body: Box<Stmt>,
        /// Condition, tested after each iteration.
        cond: Expr,
    },
    /// `for (init cond; step) body`
    For {
        /// First clause.
        init: ForInit,
        /// Second clause; `None` means "always true".
        cond: Option<Expr>,
        /// Third clause.
        step: Option<Expr>,
        /// Loop body.
        body: Box<Stmt>,
    },
    /// `continue;`
    Continue,
    /// `break;`
    Break,
    /// `return [expr];`
    Return(Option<Expr>),
}

/// First clause of a `for` statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForInit {
    /// `for (int i = 0; ...)`: scoped to the loop. Boxed to keep `Stmt` small.
    Decl(Box<Declaration>),
    /// `for (i = 0; ...)` or `for (; ...)` (`None`).
    Expr(Option<Expr>),
}

/// `{ block_item* }`
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    /// Declarations and statements in source order (C99 mixing).
    pub items: Vec<BlockItem>,
    /// From `{` to `}` inclusive.
    pub span: Span,
}

/// `block_item`
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockItem {
    /// A local declaration.
    Decl(Declaration),
    /// A statement.
    Stmt(Stmt),
}

impl BlockItem {
    /// Source location of the item.
    pub fn span(&self) -> Span {
        match self {
            BlockItem::Decl(d) => d.span,
            BlockItem::Stmt(s) => s.span,
        }
    }
}

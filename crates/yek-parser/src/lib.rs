//! Recursive-descent / precedence-climbing parser producing the AST. (Sprints 00-07..00-11)
//!
//! Sprint 00-07 implements the **expression parser** (EXPR-01 .. EXPR-08): identifiers, integer and
//! character constants, string literals, parentheses, unary `+ - ! ~`, prefix and postfix `++ --`,
//! all binary operators (precedence climbing, table in `docs/grammar.md`), `?:`, assignment and the
//! comma operator. Forms that belong to later sprints (calls, subscripts, member access, `&`, `*`,
//! casts, `sizeof`) are rejected with a clear "not supported yet" diagnostic.
//!
//! See `docs/parser.md` for the design and the error codes (`E02xx`).

mod expr;

use yek_ast::Expr;
use yek_diagnostics::Diagnostic;

pub use expr::Parser;

/// Result of parsing a piece of source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed<T> {
    /// The parsed tree, or `None` if the input had errors (a partial tree is never returned).
    pub value: Option<T>,
    /// Lexical errors followed by syntax errors, in the order they were found.
    pub diagnostics: Vec<Diagnostic>,
}

impl<T> Parsed<T> {
    /// True if there is a value and no diagnostics.
    pub fn is_ok(&self) -> bool {
        self.value.is_some() && self.diagnostics.is_empty()
    }
}

/// Parses `source` as exactly one `expression` (comma operator included) followed by end of input.
pub fn parse_expression(source: &str) -> Parsed<Expr> {
    let mut p = Parser::new(source);
    let value = p.parse_expression();
    let value = match value {
        Some(e) if p.at_eof() => Some(e),
        Some(_) => {
            p.report_trailing();
            None
        }
        None => None,
    };
    Parsed {
        value,
        diagnostics: p.into_diagnostics(),
    }
}

/// Parses `source` as exactly one `assignment_expr` (no top-level comma) followed by end of input.
pub fn parse_assignment_expression(source: &str) -> Parsed<Expr> {
    let mut p = Parser::new(source);
    let value = match p.parse_assignment() {
        Some(e) if p.at_eof() => Some(e),
        Some(_) => {
            p.report_trailing();
            None
        }
        None => None,
    };
    Parsed {
        value,
        diagnostics: p.into_diagnostics(),
    }
}

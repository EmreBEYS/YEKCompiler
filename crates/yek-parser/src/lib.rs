//! Recursive-descent / precedence-climbing parser producing the AST. (Sprints 00-07..00-11, 00-15)
//!
//! Sprint 00-15 adds casts and `sizeof` (EXPR-10).
//!
//! Sprint 00-11 adds the **function parser** (DECL-02, DECL-03, STMT-07, EXPR-09): calls, `return`,
//! function declarators with parameter lists, function definitions and the file-level
//! [`parse_translation_unit`].
//!
//! Sprint 00-10 adds the **loops** (STMT-04 .. STMT-06): `while`, `do ... while`, `for`, `break` and
//! `continue`, reached through [`parse_statement`] and [`parse_block_items`].
//!
//! Sprint 00-09 adds the **statement parser** (STMT-01 .. STMT-03): expression and null statements,
//! compound statements with mixed declarations, and `if`/`else`; see [`parse_statement`] and
//! [`parse_block_items`].
//!
//! Sprint 00-08 adds the **declaration parser** (DECL-01): scalar variable declarations with
//! initializers, see [`parse_declaration`] and [`parse_declarations`].
//!
//! Sprint 00-07 implements the **expression parser** (EXPR-01 .. EXPR-08): identifiers, integer and
//! character constants, string literals, parentheses, unary `+ - ! ~`, prefix and postfix `++ --`,
//! all binary operators (precedence climbing, table in `docs/grammar.md`), `?:`, assignment and the
//! comma operator. Forms that belong to later sprints (subscripts, member access, `&`, `*`) are rejected with a clear "not supported yet" diagnostic.
//!
//! See `docs/parser.md` for the design and the error codes (`E02xx`).

mod decl;
mod expr;
mod stmt;

use yek_ast::{BlockItem, Declaration, Expr, Span, Stmt, TranslationUnit};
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

/// Parses `source` as exactly one `declaration` followed by end of input.
pub fn parse_declaration(source: &str) -> Parsed<Declaration> {
    let mut p = Parser::new(source);
    let value = match p.parse_declaration() {
        Some(d) if p.at_eof() => Some(d),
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

/// Parses `source` as a sequence of declarations. After a syntax error the parser skips to the next `;`
/// and goes on, so several errors can be reported; `value` is `None` if there was any.
pub fn parse_declarations(source: &str) -> Parsed<Vec<Declaration>> {
    let mut p = Parser::new(source);
    let mut items = Vec::new();
    let mut failed = false;
    while !p.at_eof() {
        match p.parse_declaration() {
            Some(d) => items.push(d),
            None => {
                failed = true;
                p.recover_to_semicolon();
            }
        }
    }
    let diagnostics = p.into_diagnostics();
    let failed = failed || !diagnostics.is_empty();
    Parsed {
        value: if failed { None } else { Some(items) },
        diagnostics,
    }
}

/// Parses `source` as exactly one `statement` followed by end of input. Errors inside a compound
/// statement are recovered from, so several can be reported; `value` is `None` if there was any.
pub fn parse_statement(source: &str) -> Parsed<Stmt> {
    let mut p = Parser::new(source);
    let value = match p.parse_statement() {
        Some(s) if p.at_eof() => Some(s),
        Some(_) => {
            p.report_trailing_statement();
            None
        }
        None => None,
    };
    Parsed {
        value,
        diagnostics: p.into_diagnostics(),
    }
}

/// Parses `source` as a sequence of block items (declarations and statements), as found between the
/// braces of a compound statement. After an error the parser skips to the next `;` and goes on;
/// `value` is `None` if there was any error.
pub fn parse_block_items(source: &str) -> Parsed<Vec<BlockItem>> {
    let mut p = Parser::new(source);
    let mut items = Vec::new();
    let mut failed = false;
    while !p.at_eof() {
        let before = p.position();
        match p.parse_block_item() {
            Some(item) => items.push(item),
            None => {
                failed = true;
                p.recover_in_block();
                if p.position() == before {
                    p.skip_token(); // a stray `}` must not stall the loop
                }
            }
        }
    }
    let diagnostics = p.into_diagnostics();
    let failed = failed || !diagnostics.is_empty();
    Parsed {
        value: if failed { None } else { Some(items) },
        diagnostics,
    }
}

/// Parses `source` as a whole file (`translation_unit`): function definitions, prototypes and
/// declarations. After an error the parser skips to the next `;` outside braces (or past the closing
/// `}` of a body) and goes on; `value` is `None` if there was any error.
pub fn parse_translation_unit(source: &str) -> Parsed<TranslationUnit> {
    let mut p = Parser::new(source);
    let mut items = Vec::new();
    let mut failed = false;
    while !p.at_eof() {
        let before = p.position();
        match p.parse_external_declaration() {
            Some(item) => items.push(item),
            None => {
                failed = true;
                if !p.synced {
                    p.recover_top_level();
                }
                if p.position() == before {
                    p.skip_token(); // always make progress
                }
            }
        }
    }
    let diagnostics = p.into_diagnostics();
    let failed = failed || !diagnostics.is_empty();
    let end = u32::try_from(source.len()).unwrap_or(u32::MAX);
    Parsed {
        value: if failed {
            None
        } else {
            Some(TranslationUnit {
                items,
                span: Span::new(0, end),
            })
        },
        diagnostics,
    }
}

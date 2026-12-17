//! Statement parsing: expression and null statements, compound statements and `if`/`else` (Sprint 00-09).
//!
//! Implemented now (STMT-01 .. STMT-03). Loops, `break`/`continue` (Sprint 00-10) and `return`
//! (Sprint 00-11) are in the grammar but report E0202; `switch`/`case`/`default`, `goto` and labels are
//! outside the subset (E0207).
//!
//! Error recovery is per block item: after a syntax error the parser skips to the next `;` (or to the
//! `}` that closes the block) and goes on, so one run reports several errors. A statement or block that
//! had an error yields no tree.

use yek_ast::{Block, BlockItem, Span, Stmt, StmtKind};
use yek_diagnostics::Diagnostic;
use yek_lexer::{Keyword, Punct, TokenKind};

use crate::expr::{PResult, Parser, Reported};

impl Parser<'_> {
    /// `statement`. The first error ends the statement (`None`); inside a compound statement the
    /// parser recovers on its own and keeps looking for further errors.
    pub fn parse_statement(&mut self) -> Option<Stmt> {
        self.synced = false;
        self.statement().ok()
    }

    /// `compound_statement ::= '{' { block_item } '}'`
    pub fn parse_compound_statement(&mut self) -> Option<Block> {
        self.synced = false;
        self.compound().ok()
    }

    /// `block_item ::= declaration | statement`. Does not recover; see [`Parser::recover_in_block`].
    pub fn parse_block_item(&mut self) -> Option<BlockItem> {
        self.synced = false;
        self.block_item().ok()
    }

    /// Error recovery inside a block: skips to just after the next `;` at the current nesting depth,
    /// or stops before a `}` that closes the enclosing block, or at end of input.
    pub fn recover_in_block(&mut self) {
        let mut depth = 0usize;
        loop {
            let t = self.peek();
            match t.kind {
                TokenKind::Eof => return,
                TokenKind::Punct(Punct::RBrace) => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                }
                TokenKind::Punct(Punct::LBrace) => depth += 1,
                TokenKind::Punct(Punct::Semi) if depth == 0 => {
                    self.bump();
                    return;
                }
                _ => {}
            }
            self.bump();
        }
    }

    fn block_item(&mut self) -> PResult<BlockItem> {
        if self.starts_declaration() {
            self.declaration().map(BlockItem::Decl)
        } else {
            self.statement().map(BlockItem::Stmt)
        }
    }

    fn statement(&mut self) -> PResult<Stmt> {
        let t = self.peek();
        match t.kind {
            TokenKind::Punct(Punct::LBrace) => {
                let block = self.compound()?;
                let span = block.span;
                Ok(Stmt::new(StmtKind::Compound(block), span))
            }
            TokenKind::Punct(Punct::Semi) => {
                self.bump();
                Ok(Stmt::new(StmtKind::Expr(None), t.span))
            }
            TokenKind::Keyword(Keyword::If) => self.if_statement(),
            TokenKind::Keyword(Keyword::While) => {
                Err(self.not_yet(t.span, "a `while` loop", "STMT-04", 10))
            }
            TokenKind::Keyword(Keyword::Do) => {
                Err(self.not_yet(t.span, "a `do` loop", "STMT-04", 10))
            }
            TokenKind::Keyword(Keyword::For) => {
                Err(self.not_yet(t.span, "a `for` loop", "STMT-05", 10))
            }
            TokenKind::Keyword(Keyword::Break) => {
                Err(self.not_yet(t.span, "`break`", "STMT-06", 10))
            }
            TokenKind::Keyword(Keyword::Continue) => {
                Err(self.not_yet(t.span, "`continue`", "STMT-06", 10))
            }
            TokenKind::Keyword(Keyword::Return) => {
                Err(self.not_yet(t.span, "`return`", "STMT-07", 11))
            }
            TokenKind::Keyword(k) if k.unsupported_feature().is_some_and(is_stmt_row) => {
                let id = k.unsupported_feature().unwrap_or("STMT-08");
                Err(self.unsupported_statement(t.span, &format!("`{}`", k.as_str()), id))
            }
            TokenKind::Ident if self.peek_nth(1).is_punct(Punct::Colon) => {
                Err(self.unsupported_statement(t.span, "a label", "STMT-09"))
            }
            _ => self.expression_statement(),
        }
    }

    /// `expression_statement ::= expression ';'` (the null statement `;` is handled by the caller).
    fn expression_statement(&mut self) -> PResult<Stmt> {
        let e = self.expression()?;
        match self.eat(Punct::Semi) {
            Some(semi) => {
                let span = e.span.merge(semi.span);
                Ok(Stmt::new(StmtKind::Expr(Some(e)), span))
            }
            None => Err(self.unexpected("`;`")),
        }
    }

    /// `selection_statement ::= 'if' '(' expression ')' statement [ 'else' statement ]`
    ///
    /// `else` binds to the nearest `if` because the inner `if` parses its own `else` first.
    fn if_statement(&mut self) -> PResult<Stmt> {
        let kw = self.bump();
        let Some(open) = self.eat(Punct::LParen) else {
            return Err(self.unexpected("`(` after `if`"));
        };
        let cond = self.expression()?;
        if self.eat(Punct::RParen).is_none() {
            return Err(self.unexpected_unclosed("`)`", open.span, "unclosed `(` here"));
        }
        // A body that failed inside a block has already resynchronised (`synced`); the rest of the `if`
        // is still parsed then, so that its `else` is not reported as a stray token.
        self.synced = false;
        let then = self.statement();
        if then.is_err() && !self.synced {
            return Err(Reported);
        }
        let mut otherwise = None;
        if self.peek().is_keyword(Keyword::Else) {
            self.bump();
            self.synced = false;
            let o = self.statement();
            if o.is_err() && !self.synced {
                return Err(Reported);
            }
            otherwise = Some(o);
        }
        match (then, otherwise) {
            (Ok(then), None) => Ok(self.finish_if(kw.span, cond, then, None)),
            (Ok(then), Some(Ok(o))) => Ok(self.finish_if(kw.span, cond, then, Some(o))),
            _ => {
                self.synced = true;
                Err(Reported)
            }
        }
    }

    fn finish_if(
        &self,
        kw: Span,
        cond: yek_ast::Expr,
        then: Stmt,
        otherwise: Option<Stmt>,
    ) -> Stmt {
        let end = otherwise.as_ref().map_or(then.span, |o| o.span);
        Stmt::new(
            StmtKind::If {
                cond,
                then: Box::new(then),
                otherwise: otherwise.map(Box::new),
            },
            kw.merge(end),
        )
    }

    /// `compound_statement`: parses every item, recovering after each bad one, and consumes the `}`.
    fn compound(&mut self) -> PResult<Block> {
        let open = self.bump();
        let mut items = Vec::new();
        let mut failed = false;
        while !self.at_eof() && !self.peek().is_punct(Punct::RBrace) {
            self.synced = false;
            match self.block_item() {
                Ok(item) => items.push(item),
                Err(Reported) => {
                    failed = true;
                    if !self.synced {
                        let before = self.position();
                        self.recover_in_block();
                        if self.position() == before && !self.peek().is_punct(Punct::RBrace) {
                            self.bump(); // always make progress
                        }
                    }
                }
            }
        }
        let Some(close) = self.eat(Punct::RBrace) else {
            let _ = self.unexpected_unclosed("`}`", open.span, "unclosed `{` here");
            self.synced = true; // the end of input was reached
            return Err(Reported);
        };
        if failed {
            self.synced = true;
            return Err(Reported);
        }
        self.synced = false;
        Ok(Block {
            items,
            span: open.span.merge(close.span),
        })
    }

    /// `E0207`: a statement form that is outside the C subset.
    fn unsupported_statement(&mut self, span: Span, what: &str, id: &str) -> Reported {
        self.diags.push(
            Diagnostic::error(
                format!("{what} is not supported by yekc (see docs/c-subset.md, {id})"),
                span,
            )
            .with_code("E0207")
            .with_label("not part of the supported C subset"),
        );
        Reported
    }
}

/// True for the feature rows of statements that are outside the subset (`STMT-08`, `STMT-09`).
fn is_stmt_row(id: &str) -> bool {
    id.starts_with("STMT-")
}

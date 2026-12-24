//! Expression parsing: precedence climbing over the token stream.

use yek_ast::{AssignOp, BinaryOp, Expr, ExprKind, IntLit, IntRadix, Span, TypeName, UnaryOp};
use yek_diagnostics::Diagnostic;
use yek_lexer::literal::{decode_char, decode_int, decode_string, Radix};
use yek_lexer::{lex, Keyword, Punct, Token, TokenKind};

use crate::decl::starts_specifiers;

/// Marker: an error was already recorded in the parser's diagnostics.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reported;

pub(crate) type PResult<T> = Result<T, Reported>;

/// Parser over one source text. Holds the tokens and collects diagnostics.
///
/// Within an expression there is no error recovery: the first syntax error ends the expression
/// (`None`), because a half-parsed expression has no meaningful tree. Recovery happens one level up, per
/// declaration or statement (Sprints 00-08 to 00-10).
#[derive(Debug)]
pub struct Parser<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    pos: usize,
    pub(crate) diags: Vec<Diagnostic>,
    lex_spans: Vec<Span>,
    /// Set by a compound statement that failed but already skipped to its own `}`: the caller must not
    /// run error recovery again (see `stmt.rs`).
    pub(crate) synced: bool,
}

impl<'a> Parser<'a> {
    /// Lexes `source`; lexical errors become the first diagnostics.
    pub fn new(source: &'a str) -> Parser<'a> {
        let lexed = lex(source);
        let lex_spans = lexed.errors.iter().map(|e| e.span).collect();
        let diags = lexed.errors.iter().map(|e| e.to_diagnostic()).collect();
        Parser {
            source,
            tokens: lexed.tokens,
            pos: 0,
            diags,
            lex_spans,
            synced: false,
        }
    }

    /// The source text being parsed.
    pub(crate) fn source(&self) -> &'a str {
        self.source
    }

    /// Diagnostics collected so far.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diags
    }

    /// Consumes the parser, returning its diagnostics.
    pub fn into_diagnostics(self) -> Vec<Diagnostic> {
        self.diags
    }

    /// True when the next token is end of input.
    pub fn at_eof(&self) -> bool {
        self.peek().kind == TokenKind::Eof
    }

    /// Reports "unexpected token" for whatever follows a complete expression.
    pub fn report_trailing(&mut self) {
        let _ = self.unexpected("end of expression");
    }

    /// Reports "unexpected token" for whatever follows a complete statement.
    pub fn report_trailing_statement(&mut self) {
        let _ = self.unexpected("end of statement");
    }

    /// Skips one token (used by recovery loops that must make progress).
    pub fn skip_token(&mut self) {
        self.bump();
    }

    // ---- token helpers -------------------------------------------------------------------

    pub(crate) fn peek(&self) -> Token {
        self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    /// The token `n` places after the next one (`0` is [`Parser::peek`]).
    pub(crate) fn peek_nth(&self, n: usize) -> Token {
        self.tokens[(self.pos + n).min(self.tokens.len() - 1)]
    }

    /// Index of the next token; lets recovery code check that it made progress.
    pub(crate) fn position(&self) -> usize {
        self.pos
    }

    pub(crate) fn bump(&mut self) -> Token {
        let t = self.peek();
        if t.kind != TokenKind::Eof {
            self.pos += 1;
        }
        t
    }

    /// The token before the next one.
    fn previous(&self) -> Token {
        self.tokens[self.pos.saturating_sub(1)]
    }

    pub(crate) fn eat(&mut self, p: Punct) -> Option<Token> {
        if self.peek().is_punct(p) {
            Some(self.bump())
        } else {
            None
        }
    }

    fn describe(&self, t: Token) -> String {
        match t.kind {
            TokenKind::Eof => "end of input".to_string(),
            _ => match t.text(self.source) {
                Some(s) => format!("`{s}`"),
                None => "token".to_string(),
            },
        }
    }

    /// Records `E0201 expected <what>, found <token>` unless the token is already a lexical error.
    pub(crate) fn unexpected(&mut self, what: &str) -> Reported {
        let t = self.peek();
        if t.kind == TokenKind::Error || self.lex_spans.contains(&t.span) {
            return Reported; // the lexer already said what is wrong here
        }
        let found = self.describe(t);
        self.diags.push(
            Diagnostic::error(format!("expected {what}, found {found}"), t.span)
                .with_code("E0201")
                .with_label(format!("expected {what}")),
        );
        Reported
    }

    /// Like [`Parser::unexpected`], plus a secondary label on the opening delimiter that is still unclosed.
    pub(crate) fn unexpected_unclosed(&mut self, what: &str, open: Span, label: &str) -> Reported {
        let e = self.unexpected(what);
        if !self.lex_spans.contains(&self.peek().span) {
            if let Some(d) = self.diags.last_mut() {
                d.secondary.push(yek_diagnostics::Label {
                    span: open,
                    message: label.to_string(),
                });
            }
        }
        e
    }

    /// Records `E0202`: a construct that the grammar has but a later sprint implements.
    pub(crate) fn not_yet(&mut self, span: Span, what: &str, id: &str, sprint: u32) -> Reported {
        self.diags.push(
            Diagnostic::error(
                format!(
                    "{what} is not supported by the parser yet (see docs/c-subset.md, {id}; planned for Sprint 00-{sprint:02})"
                ),
                span,
            )
            .with_code("E0202")
            .with_label("not supported yet"),
        );
        Reported
    }

    // ---- grammar -------------------------------------------------------------------------

    /// `expression ::= assignment_expr { ',' assignment_expr }`
    pub fn parse_expression(&mut self) -> Option<Expr> {
        self.expression().ok()
    }

    /// `assignment_expr`
    pub fn parse_assignment(&mut self) -> Option<Expr> {
        self.assignment().ok()
    }

    pub(crate) fn expression(&mut self) -> PResult<Expr> {
        let first = self.assignment()?;
        if !self.peek().is_punct(Punct::Comma) {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.eat(Punct::Comma).is_some() {
            items.push(self.assignment()?);
        }
        let span = items[0].span.merge(items[items.len() - 1].span);
        Ok(Expr::new(ExprKind::Comma(items), span))
    }

    /// Parses a `conditional_expr`, then, if an assignment operator follows, checks that the
    /// result is a `unary_expr` (grammar ambiguity 4) and parses the right side (right associative).
    pub(crate) fn assignment(&mut self) -> PResult<Expr> {
        let lhs = self.conditional()?;
        let t = self.peek();
        let TokenKind::Punct(p) = t.kind else {
            return Ok(lhs);
        };
        let Some(op) = assign_op(p) else {
            return Ok(lhs);
        };
        if !lhs.is_unary_expr() {
            self.diags.push(
                Diagnostic::error("invalid left-hand side of assignment", lhs.span)
                    .with_code("E0203")
                    .with_label("cannot be assigned to")
                    .with_secondary(t.span, "assignment operator"),
            );
            return Err(Reported);
        }
        self.bump();
        let rhs = self.assignment()?;
        let span = lhs.span.merge(rhs.span);
        Ok(Expr::new(
            ExprKind::Assign {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span,
        ))
    }

    /// `conditional_expr ::= logical_or_expr [ '?' expression ':' conditional_expr ]`
    fn conditional(&mut self) -> PResult<Expr> {
        let cond = self.binary(1)?;
        if self.eat(Punct::Question).is_none() {
            return Ok(cond);
        }
        let then = self.expression()?;
        if self.eat(Punct::Colon).is_none() {
            return Err(self.unexpected("`:` of the conditional expression"));
        }
        let otherwise = self.conditional()?;
        let span = cond.span.merge(otherwise.span);
        Ok(Expr::new(
            ExprKind::Conditional {
                cond: Box::new(cond),
                then: Box::new(then),
                otherwise: Box::new(otherwise),
            },
            span,
        ))
    }

    /// Precedence climbing for the left-associative binary operators (levels from
    /// [`BinaryOp::precedence`]; `min_prec` is the loosest level accepted).
    fn binary(&mut self, min_prec: u8) -> PResult<Expr> {
        let mut lhs = self.cast()?;
        while let TokenKind::Punct(p) = self.peek().kind {
            let Some(op) = binary_op(p) else { break };
            let prec = op.precedence();
            if prec < min_prec {
                break;
            }
            self.bump();
            let rhs = self.binary(prec + 1)?; // left associative
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            );
        }
        Ok(lhs)
    }

    /// `cast_expr ::= unary_expr | '(' type_name ')' cast_expr`
    fn cast(&mut self) -> PResult<Expr> {
        if !self.at_type_in_parens() {
            return self.unary();
        }
        let open = self.bump();
        let ty = self.type_name_in_parens(open)?;
        let operand = self.cast()?;
        let span = open.span.merge(operand.span);
        Ok(Expr::new(
            ExprKind::Cast {
                ty: Box::new(ty),
                operand: Box::new(operand),
            },
            span,
        ))
    }

    /// `'sizeof' unary_expr | 'sizeof' '(' type_name ')'`
    fn sizeof(&mut self) -> PResult<Expr> {
        let keyword = self.bump();
        if !self.at_type_in_parens() {
            let operand = self.unary()?;
            let span = keyword.span.merge(operand.span);
            return Ok(Expr::new(ExprKind::SizeofExpr(Box::new(operand)), span));
        }
        let open = self.bump();
        let ty = self.type_name_in_parens(open)?;
        // the token just consumed is the `)`
        let span = keyword.span.merge(self.previous().span);
        Ok(Expr::new(ExprKind::SizeofType(Box::new(ty)), span))
    }

    /// True for `(` followed by a keyword that begins a type. A typedef name is an identifier and looks
    /// like a parenthesised expression (grammar ambiguity 1).
    fn at_type_in_parens(&self) -> bool {
        self.peek().is_punct(Punct::LParen) && starts_specifiers(self.peek_nth(1))
    }

    /// The `type_name ')'` of a cast or `sizeof`, after its `(`.
    fn type_name_in_parens(&mut self, open: Token) -> PResult<TypeName> {
        let ty = self.type_name()?;
        if self.eat(Punct::RParen).is_none() {
            return Err(self.unexpected_unclosed(
                "`)` after the type name",
                open.span,
                "unclosed `(` here",
            ));
        }
        let next = self.peek();
        if next.is_punct(Punct::LBrace) {
            self.diags.push(
                Diagnostic::error(
                    "a compound literal is not supported by yekc (see docs/c-subset.md, DECL-10)",
                    open.span.merge(next.span),
                )
                .with_code("E0208")
                .with_label("not part of the supported C subset"),
            );
            return Err(Reported);
        }
        Ok(ty)
    }

    /// `unary_expr`; the operand of `+ - ! ~` is a `cast_expr`, that of `++ --` a `unary_expr`.
    fn unary(&mut self) -> PResult<Expr> {
        let t = self.peek();
        let op = match t.kind {
            TokenKind::Punct(Punct::Plus) => Some(UnaryOp::Plus),
            TokenKind::Punct(Punct::Minus) => Some(UnaryOp::Neg),
            TokenKind::Punct(Punct::Bang) => Some(UnaryOp::Not),
            TokenKind::Punct(Punct::Tilde) => Some(UnaryOp::BitNot),
            TokenKind::Punct(Punct::PlusPlus) => Some(UnaryOp::PreInc),
            TokenKind::Punct(Punct::MinusMinus) => Some(UnaryOp::PreDec),
            TokenKind::Punct(Punct::Amp) => {
                return Err(self.not_yet(t.span, "the address-of operator `&`", "EXPR-12", 28))
            }
            TokenKind::Punct(Punct::Star) => {
                return Err(self.not_yet(t.span, "the dereference operator `*`", "EXPR-12", 28))
            }
            TokenKind::Keyword(Keyword::Sizeof) => {
                return self.sizeof();
            }
            _ => None,
        };
        match op {
            Some(op) => {
                self.bump();
                let operand = match op {
                    UnaryOp::PreInc | UnaryOp::PreDec => self.unary()?,
                    _ => self.cast()?,
                };
                let span = t.span.merge(operand.span);
                Ok(Expr::new(
                    ExprKind::Unary {
                        op,
                        operand: Box::new(operand),
                    },
                    span,
                ))
            }
            None => self.postfix(),
        }
    }

    /// `'(' [ argument_list ] ')'` after a postfix expression; `argument_list ::= assignment_expr { ',' assignment_expr }`.
    /// A comma between arguments separates them (it is not the comma operator).
    fn call(&mut self, callee: Expr) -> PResult<Expr> {
        let open = self.bump();
        let mut args = Vec::new();
        if !self.peek().is_punct(Punct::RParen) {
            loop {
                args.push(self.assignment()?);
                if self.eat(Punct::Comma).is_none() {
                    break;
                }
            }
        }
        let Some(close) = self.eat(Punct::RParen) else {
            return Err(self.unexpected_unclosed(
                "`,` or `)` in the argument list",
                open.span,
                "unclosed `(` here",
            ));
        };
        let span = callee.span.merge(close.span);
        Ok(Expr::new(
            ExprKind::Call {
                callee: Box::new(callee),
                args,
            },
            span,
        ))
    }

    /// `postfix_expr`: calls and postfix `++` `--`; `[]`, `.` and `->` arrive later.
    fn postfix(&mut self) -> PResult<Expr> {
        let mut e = self.primary()?;
        loop {
            let t = self.peek();
            let op = match t.kind {
                TokenKind::Punct(Punct::PlusPlus) => UnaryOp::PostInc,
                TokenKind::Punct(Punct::MinusMinus) => UnaryOp::PostDec,
                TokenKind::Punct(Punct::LParen) => {
                    e = self.call(e)?;
                    continue;
                }
                TokenKind::Punct(Punct::LBracket) => {
                    return Err(self.not_yet(t.span, "the subscript operator `[]`", "EXPR-12", 28))
                }
                TokenKind::Punct(Punct::Dot) | TokenKind::Punct(Punct::Arrow) => {
                    return Err(self.not_yet(t.span, "member access", "EXPR-13", 29))
                }
                _ => return Ok(e),
            };
            self.bump();
            let span = e.span.merge(t.span);
            e = Expr::new(
                ExprKind::Unary {
                    op,
                    operand: Box::new(e),
                },
                span,
            );
        }
    }

    /// `primary_expr`
    fn primary(&mut self) -> PResult<Expr> {
        let t = self.peek();
        match t.kind {
            TokenKind::Ident => {
                self.bump();
                let name = t.text(self.source).unwrap_or_default().to_string();
                Ok(Expr::new(ExprKind::Ident(name), t.span))
            }
            TokenKind::IntConst => {
                self.bump();
                let text = t.text(self.source).unwrap_or_default();
                match decode_int(text) {
                    Ok(v) => Ok(Expr::new(
                        ExprKind::IntLit(IntLit {
                            value: v.value,
                            radix: match v.radix {
                                Radix::Decimal => IntRadix::Decimal,
                                Radix::Octal => IntRadix::Octal,
                                Radix::Hex => IntRadix::Hex,
                            },
                            unsigned: v.unsigned,
                            longs: v.longs,
                        }),
                        t.span,
                    )),
                    Err(_) => Err(self.literal_failed(t.span)),
                }
            }
            TokenKind::CharConst => {
                self.bump();
                match decode_char(t.text(self.source).unwrap_or_default()) {
                    Ok(v) => Ok(Expr::new(ExprKind::CharLit(v), t.span)),
                    Err(_) => Err(self.literal_failed(t.span)),
                }
            }
            TokenKind::StringLiteral => {
                self.bump();
                let next = self.peek();
                if next.kind == TokenKind::StringLiteral {
                    return Err(self.not_yet(
                        next.span,
                        "concatenation of adjacent string literals",
                        "LEX-06",
                        28,
                    ));
                }
                match decode_string(t.text(self.source).unwrap_or_default()) {
                    Ok(v) => Ok(Expr::new(ExprKind::StringLit(v), t.span)),
                    Err(_) => Err(self.literal_failed(t.span)),
                }
            }
            TokenKind::Punct(Punct::LParen) => self.paren(),
            _ => Err(self.unexpected("an expression")),
        }
    }

    fn paren(&mut self) -> PResult<Expr> {
        let open = self.bump();
        let inner = self.expression()?;
        match self.eat(Punct::RParen) {
            Some(close) => Ok(Expr::new(
                ExprKind::Paren(Box::new(inner)),
                open.span.merge(close.span),
            )),
            None => Err(self.unexpected_unclosed("`)`", open.span, "unclosed `(` here")),
        }
    }

    /// A literal token could not be decoded. The lexer reports why; add a diagnostic only if it did not.
    fn literal_failed(&mut self, span: Span) -> Reported {
        if !self.lex_spans.contains(&span) {
            self.diags
                .push(Diagnostic::error("invalid literal", span).with_code("E0204"));
        }
        Reported
    }
}

/// Maps a punctuator to its assignment operator.
fn assign_op(p: Punct) -> Option<AssignOp> {
    use Punct::*;
    Some(match p {
        Assign => AssignOp::Assign,
        StarAssign => AssignOp::Mul,
        SlashAssign => AssignOp::Div,
        PercentAssign => AssignOp::Rem,
        PlusAssign => AssignOp::Add,
        MinusAssign => AssignOp::Sub,
        ShlAssign => AssignOp::Shl,
        ShrAssign => AssignOp::Shr,
        AmpAssign => AssignOp::BitAnd,
        CaretAssign => AssignOp::BitXor,
        PipeAssign => AssignOp::BitOr,
        _ => return None,
    })
}

/// Maps a punctuator to its binary operator.
fn binary_op(p: Punct) -> Option<BinaryOp> {
    use Punct::*;
    Some(match p {
        Star => BinaryOp::Mul,
        Slash => BinaryOp::Div,
        Percent => BinaryOp::Rem,
        Plus => BinaryOp::Add,
        Minus => BinaryOp::Sub,
        Shl => BinaryOp::Shl,
        Shr => BinaryOp::Shr,
        Lt => BinaryOp::Lt,
        Gt => BinaryOp::Gt,
        Le => BinaryOp::Le,
        Ge => BinaryOp::Ge,
        EqEq => BinaryOp::Eq,
        Ne => BinaryOp::Ne,
        Amp => BinaryOp::BitAnd,
        Caret => BinaryOp::BitXor,
        Pipe => BinaryOp::BitOr,
        AmpAmp => BinaryOp::LogAnd,
        PipePipe => BinaryOp::LogOr,
        _ => return None,
    })
}

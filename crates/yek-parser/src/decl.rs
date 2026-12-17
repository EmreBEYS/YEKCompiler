//! Declaration parsing: specifiers, declarators and initializers (Sprint 00-08).
//!
//! Implemented now (DECL-01): `declaration_specifiers` made of `void char short int long signed unsigned
//! _Bool const`, a list of `init_declarator`s with a plain name, and scalar initializers (`= assignment_expr`).
//! Everything else in the `declaration` rule belongs to a later sprint and is reported with E0202 naming the
//! feature row; keywords outside the subset are reported with E0205.

use yek_ast::{
    DeclSpecs, Declaration, Declarator, Ident, InitDeclarator, Initializer, InitializerKind, Span,
    Spanned, TypeQualifier, TypeSpecifier,
};
use yek_diagnostics::Diagnostic;
use yek_lexer::{Keyword, Punct, TokenKind};

use crate::expr::{PResult, Parser, Reported};

impl Parser<'_> {
    /// True if the next token can begin `declaration_specifiers`: a type, `const`, a storage class,
    /// `struct`/`enum`, or a keyword that is a declaration specifier outside the subset (so the
    /// declaration parser, not the expression parser, explains why it is rejected).
    ///
    /// Typedef names are identifiers and cannot be recognised here (grammar ambiguity 1).
    pub fn starts_declaration(&self) -> bool {
        match self.peek().kind {
            TokenKind::Keyword(k) => spec_keyword(k),
            _ => false,
        }
    }

    /// `declaration ::= declaration_specifiers [ init_declarator_list ] ';'`
    ///
    /// The first error ends the declaration (`None`); call [`Parser::recover_to_semicolon`] to resume.
    pub fn parse_declaration(&mut self) -> Option<Declaration> {
        self.declaration().ok()
    }

    /// Error recovery: skips tokens up to and including the next `;`, or to end of input.
    pub fn recover_to_semicolon(&mut self) {
        loop {
            let t = self.bump();
            if t.kind == TokenKind::Eof || t.is_punct(Punct::Semi) {
                return;
            }
        }
    }

    pub(crate) fn declaration(&mut self) -> PResult<Declaration> {
        let specs = self.decl_specs()?;
        let mut declarators = Vec::new();
        if !self.peek().is_punct(Punct::Semi) {
            loop {
                declarators.push(self.init_declarator()?);
                if self.eat(Punct::Comma).is_none() {
                    break;
                }
            }
        }
        let Some(semi) = self.eat(Punct::Semi) else {
            return Err(self.unexpected("`,` or `;`"));
        };
        let span = specs.span.merge(semi.span);
        Ok(Declaration {
            specs,
            declarators,
            span,
        })
    }

    /// `declaration_specifiers ::= specifier { specifier }`
    fn decl_specs(&mut self) -> PResult<DeclSpecs> {
        let mut specs = DeclSpecs::default();
        let mut span: Option<Span> = None;
        loop {
            let t = self.peek();
            let TokenKind::Keyword(k) = t.kind else { break };
            let ty = match k {
                Keyword::Void => TypeSpecifier::Void,
                Keyword::Char => TypeSpecifier::Char,
                Keyword::Short => TypeSpecifier::Short,
                Keyword::Int => TypeSpecifier::Int,
                Keyword::Long => TypeSpecifier::Long,
                Keyword::Signed => TypeSpecifier::Signed,
                Keyword::Unsigned => TypeSpecifier::Unsigned,
                Keyword::Bool => TypeSpecifier::Bool,
                Keyword::Const => {
                    self.bump();
                    specs.qualifiers.push(Spanned {
                        node: TypeQualifier::Const,
                        span: t.span,
                    });
                    span = Some(span.map_or(t.span, |s| s.merge(t.span)));
                    continue;
                }
                Keyword::Struct => return Err(self.not_yet(t.span, "`struct`", "TYPE-08", 29)),
                Keyword::Enum => return Err(self.not_yet(t.span, "`enum`", "TYPE-09", 29)),
                Keyword::Typedef => return Err(self.not_yet(t.span, "`typedef`", "TYPE-10", 29)),
                Keyword::Extern | Keyword::Static => {
                    return Err(self.not_yet(
                        t.span,
                        &format!("the storage class `{}`", k.as_str()),
                        "DECL-05",
                        29,
                    ))
                }
                other => match other.unsupported_feature() {
                    Some(id) if id.starts_with("TYPE-") => {
                        return Err(self.unsupported_keyword(t.span, other, id))
                    }
                    _ => break,
                },
            };
            self.bump();
            specs.types.push(Spanned {
                node: ty,
                span: t.span,
            });
            span = Some(span.map_or(t.span, |s| s.merge(t.span)));
        }
        let Some(span) = span else {
            return Err(self.unexpected("a declaration"));
        };
        specs.span = span;
        if specs.types.is_empty() {
            self.diags.push(
                Diagnostic::error("declaration has no type specifier", span)
                    .with_code("E0206")
                    .with_label("a type is required here")
                    .with_note(
                        "implicit `int` is not supported by yekc (see docs/c-subset.md, DECL-09)",
                    ),
            );
            return Err(Reported);
        }
        Ok(specs)
    }

    /// `init_declarator ::= declarator [ '=' initializer ]`
    fn init_declarator(&mut self) -> PResult<InitDeclarator> {
        let declarator = self.declarator()?;
        let init = if self.eat(Punct::Assign).is_some() {
            Some(self.initializer()?)
        } else {
            None
        };
        let span = init
            .as_ref()
            .map_or(declarator.span, |i| declarator.span.merge(i.span));
        Ok(InitDeclarator {
            declarator,
            init,
            span,
        })
    }

    /// `declarator ::= IDENT`: pointers, arrays and function suffixes arrive in later sprints.
    fn declarator(&mut self) -> PResult<Declarator> {
        let t = self.peek();
        match t.kind {
            TokenKind::Punct(Punct::Star) => {
                return Err(self.not_yet(t.span, "a pointer declarator", "TYPE-06", 28))
            }
            TokenKind::Ident => {}
            _ => return Err(self.unexpected("a declarator name")),
        }
        self.bump();
        let name = Ident::new(t.text(self.source()).unwrap_or_default(), t.span);
        let next = self.peek();
        match next.kind {
            TokenKind::Punct(Punct::LBracket) => {
                return Err(self.not_yet(next.span, "an array declarator", "TYPE-07", 28))
            }
            TokenKind::Punct(Punct::LParen) => {
                return Err(self.not_yet(next.span, "a function declarator", "DECL-03", 11))
            }
            _ => {}
        }
        Ok(Declarator {
            pointers: Vec::new(),
            name,
            suffixes: Vec::new(),
            span: t.span,
        })
    }

    /// `initializer ::= assignment_expr`: brace lists arrive with DECL-06.
    fn initializer(&mut self) -> PResult<Initializer> {
        let t = self.peek();
        if t.is_punct(Punct::LBrace) {
            return Err(self.not_yet(t.span, "a brace initializer list", "DECL-06", 29));
        }
        let e = self.assignment()?;
        let span = e.span;
        Ok(Initializer {
            kind: InitializerKind::Expr(e),
            span,
        })
    }

    /// `E0205`: a keyword that is a declaration specifier but is outside the C subset.
    fn unsupported_keyword(&mut self, span: Span, k: Keyword, id: &str) -> Reported {
        self.diags.push(
            Diagnostic::error(
                format!(
                    "`{}` is not supported by yekc (see docs/c-subset.md, {id})",
                    k.as_str()
                ),
                span,
            )
            .with_code("E0205")
            .with_label("not part of the supported C subset"),
        );
        Reported
    }
}

/// True for keywords that can start `declaration_specifiers` (supported or rejected by the parser).
fn spec_keyword(k: Keyword) -> bool {
    use Keyword::*;
    match k {
        Void | Char | Short | Int | Long | Signed | Unsigned | Bool | Struct | Enum | Typedef
        | Extern | Static | Const => true,
        other => other
            .unsupported_feature()
            .is_some_and(|id| id.starts_with("TYPE-")),
    }
}

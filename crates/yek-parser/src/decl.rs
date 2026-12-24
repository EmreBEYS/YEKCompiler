//! Declaration parsing: specifiers, declarators and initializers (Sprint 00-08), function declarators,
//! parameter lists and function definitions (Sprint 00-11).
//!
//! Implemented now (DECL-01): `declaration_specifiers` made of `void char short int long signed unsigned
//! _Bool const`, a list of `init_declarator`s with a plain name, and scalar initializers (`= assignment_expr`).
//! Everything else in the `declaration` rule belongs to a later sprint and is reported with E0202 naming the
//! feature row; keywords outside the subset are reported with E0205.

use yek_ast::{
    DeclSpecs, Declaration, Declarator, DeclaratorSuffix, ExternalDecl, FunctionDef, Ident,
    InitDeclarator, Initializer, InitializerKind, ParamDeclarator, ParamList, Parameter, Span,
    Spanned, TypeName, TypeQualifier, TypeSpecifier,
};
use yek_diagnostics::Diagnostic;
use yek_lexer::{Keyword, Punct, Token, TokenKind};

use crate::expr::{PResult, Parser, Reported};

impl Parser<'_> {
    /// True if the next token can begin `declaration_specifiers`: a type, `const`, a storage class,
    /// `struct`/`enum`, or a keyword that is a declaration specifier outside the subset (so the
    /// declaration parser, not the expression parser, explains why it is rejected).
    ///
    /// Typedef names are identifiers and cannot be recognised here (grammar ambiguity 1).
    pub fn starts_declaration(&self) -> bool {
        starts_specifiers(self.peek())
    }

    /// `type_name ::= specifier_qualifier_list [ abstract_declarator ]`: abstract declarators (pointers
    /// and arrays) arrive in Sprint 28.
    pub(crate) fn type_name(&mut self) -> PResult<TypeName> {
        let specs = self.decl_specs()?;
        let t = self.peek();
        match t.kind {
            TokenKind::Punct(Punct::Star) => {
                Err(self.not_yet(t.span, "a pointer type", "TYPE-06", 28))
            }
            TokenKind::Punct(Punct::LBracket) => {
                Err(self.not_yet(t.span, "an array type", "TYPE-07", 28))
            }
            _ => Ok(TypeName {
                span: specs.span,
                specs,
                declarator: None,
            }),
        }
    }

    /// `declaration ::= declaration_specifiers [ init_declarator_list ] ';'`
    ///
    /// The first error ends the declaration (`None`); call [`Parser::recover_to_semicolon`] to resume.
    pub fn parse_declaration(&mut self) -> Option<Declaration> {
        self.declaration().ok()
    }

    /// `external_declaration`. The first error ends it (`None`); a function body recovers on its own.
    pub fn parse_external_declaration(&mut self) -> Option<ExternalDecl> {
        self.synced = false;
        self.external_declaration().ok()
    }

    /// Error recovery at file level: skips to just after the next `;` outside braces, or just after the
    /// `}` that closes a body or braced type (and a `;` right after it), or to end of input.
    pub fn recover_top_level(&mut self) {
        let mut depth = 0usize;
        loop {
            let t = self.bump();
            match t.kind {
                TokenKind::Eof => return,
                TokenKind::Punct(Punct::LBrace) => depth += 1,
                TokenKind::Punct(Punct::RBrace) => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        // `struct s { ... };`: the `;` belongs to the construct being skipped
                        self.eat(Punct::Semi);
                        return;
                    }
                }
                TokenKind::Punct(Punct::Semi) if depth == 0 => return,
                _ => {}
            }
        }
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
        self.declaration_rest(specs, None)
    }

    /// `external_declaration ::= function_definition | declaration`
    ///
    /// Both start with `declaration_specifiers declarator`; a `{` right after a declarator that is a
    /// plain function (`name(params)`) makes it a definition.
    pub(crate) fn external_declaration(&mut self) -> PResult<ExternalDecl> {
        let specs = self.decl_specs()?;
        if self.peek().is_punct(Punct::Semi) {
            return self
                .declaration_rest(specs, None)
                .map(ExternalDecl::Declaration);
        }
        let first = self.declarator()?;
        if self.peek().is_punct(Punct::LBrace) && is_plain_function(&first) {
            let body = self.compound()?;
            let span = specs.span.merge(body.span);
            return Ok(ExternalDecl::Function(FunctionDef {
                specs,
                declarator: first,
                body,
                span,
            }));
        }
        self.declaration_rest(specs, Some(first))
            .map(ExternalDecl::Declaration)
    }

    /// The part of a declaration after the specifiers; `first` is a declarator already parsed.
    fn declaration_rest(
        &mut self,
        specs: DeclSpecs,
        first: Option<Declarator>,
    ) -> PResult<Declaration> {
        let mut declarators = Vec::new();
        if first.is_some() || !self.peek().is_punct(Punct::Semi) {
            let mut next = first;
            loop {
                let declarator = match next.take() {
                    Some(d) => d,
                    None => self.declarator()?,
                };
                declarators.push(self.init_declarator_rest(declarator)?);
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

    /// `init_declarator ::= declarator [ '=' initializer ]`, after the declarator.
    fn init_declarator_rest(&mut self, declarator: Declarator) -> PResult<InitDeclarator> {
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

    /// `declarator ::= IDENT { declarator_suffix }`: pointers and array suffixes arrive in Sprint 28.
    /// A `( ... )` suffix is a parameter list (a function declarator).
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
        let mut suffixes = Vec::new();
        let mut span = t.span;
        loop {
            let next = self.peek();
            match next.kind {
                TokenKind::Punct(Punct::LBracket) => {
                    return Err(self.not_yet(next.span, "an array declarator", "TYPE-07", 28))
                }
                TokenKind::Punct(Punct::LParen) => {
                    let params = self.param_list()?;
                    span = span.merge(params.span);
                    suffixes.push(DeclaratorSuffix::Function(params));
                }
                _ => break,
            }
        }
        Ok(Declarator {
            pointers: Vec::new(),
            name,
            suffixes,
            span,
        })
    }

    /// `'(' [ parameter_list ] ')'` with `parameter_list ::= parameter { ',' parameter } [ ',' '...' ]`.
    /// `f()` is an empty list (prototype style, DECL-09), `f(void)` one unnamed `void` parameter.
    fn param_list(&mut self) -> PResult<ParamList> {
        let open = self.bump();
        let mut params = Vec::new();
        let mut variadic = false;
        if !self.peek().is_punct(Punct::RParen) {
            loop {
                if self.peek().is_punct(Punct::Ellipsis) {
                    let dots = self.bump();
                    if params.is_empty() {
                        return Err(self.ellipsis_alone(dots.span));
                    }
                    variadic = true;
                    break;
                }
                params.push(self.parameter()?);
                if self.eat(Punct::Comma).is_none() {
                    break;
                }
            }
        }
        let Some(close) = self.eat(Punct::RParen) else {
            let what = if variadic {
                "`)` after `...`"
            } else {
                "`,` or `)` in the parameter list"
            };
            return Err(self.unexpected_unclosed(what, open.span, "unclosed `(` here"));
        };
        Ok(ParamList {
            params,
            variadic,
            span: open.span.merge(close.span),
        })
    }

    /// `parameter_declaration ::= declaration_specifiers [ IDENT ]`: pointer and array declarators
    /// arrive in Sprint 28.
    fn parameter(&mut self) -> PResult<Parameter> {
        if !self.starts_declaration() {
            return Err(self.unexpected("a parameter type"));
        }
        let specs = self.decl_specs()?;
        let t = self.peek();
        let (declarator, span) = match t.kind {
            TokenKind::Ident => {
                self.bump();
                let name = Ident::new(t.text(self.source()).unwrap_or_default(), t.span);
                if self.peek().is_punct(Punct::LBracket) {
                    let b = self.peek();
                    return Err(self.not_yet(b.span, "an array parameter", "TYPE-07", 28));
                }
                if self.peek().is_punct(Punct::LParen) {
                    let p = self.peek();
                    return Err(self.not_yet(p.span, "a function parameter", "TYPE-06", 28));
                }
                let d = Declarator {
                    pointers: Vec::new(),
                    name,
                    suffixes: Vec::new(),
                    span: t.span,
                };
                (Some(ParamDeclarator::Named(d)), specs.span.merge(t.span))
            }
            TokenKind::Punct(Punct::Star) => {
                return Err(self.not_yet(t.span, "a pointer parameter", "TYPE-06", 28))
            }
            TokenKind::Punct(Punct::LBracket) => {
                return Err(self.not_yet(t.span, "an array parameter", "TYPE-07", 28))
            }
            _ => (None, specs.span),
        };
        Ok(Parameter {
            specs,
            declarator,
            span,
        })
    }

    /// `E0201`: `...` must follow at least one named parameter.
    fn ellipsis_alone(&mut self, span: Span) -> Reported {
        self.diags.push(
            Diagnostic::error("`...` must follow at least one parameter", span)
                .with_code("E0201")
                .with_label("a variadic function needs a named parameter first"),
        );
        Reported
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

/// True for `name(params)` and nothing else: the shape a function definition's declarator must have.
fn is_plain_function(d: &Declarator) -> bool {
    d.pointers.is_empty() && matches!(d.suffixes.as_slice(), [DeclaratorSuffix::Function(_)])
}

/// True if `t` can begin `declaration_specifiers` (see [`Parser::starts_declaration`]).
pub(crate) fn starts_specifiers(t: Token) -> bool {
    matches!(t.kind, TokenKind::Keyword(k) if spec_keyword(k))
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

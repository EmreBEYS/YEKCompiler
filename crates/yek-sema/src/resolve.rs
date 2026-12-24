//! Scope management, name resolution and the types of declarations. (File scope: Sprint 00-12; other
//! scopes: Sprint 00-13; types: Sprint 00-14)
//!
//! One walk over the tree in source order declares every name in its scope and binds every identifier
//! in an expression to the innermost declaration visible at that point (ISO C17 6.2.1).
//!
//! Scopes:
//! - A function definition opens one [`ScopeKind::Function`] scope shared by its parameters and the
//!   outermost block of its body.
//! - A parameter list that is not part of a definition opens a [`ScopeKind::Prototype`] scope.
//! - Every other compound statement opens a [`ScopeKind::Block`] scope.
//! - A `for` whose first clause is a declaration opens a [`ScopeKind::For`] scope around the whole loop.
//!
//! A name is visible from the end of its declarator, so `int x = x;` refers to the new `x`, and a
//! function must be declared before it is called.
//!
//! Redeclaration rules (ISO C17 6.7p3, 6.9p3, 6.9.2):
//! - A function may be declared any number of times and defined once.
//! - A file-scope variable may be declared any number of times (tentative definitions) and initialized once.
//! - A `typedef` name may be declared again (C11 allows repeating a typedef of the same type).
//! - A local variable or a parameter is declared once per scope.
//! - One name cannot be two kinds of thing in one scope. A block-scope prototype names the same
//!   function as a file-scope one, so it must not clash with a file-scope variable either.
//!
//! Types: every declared symbol gets the type its declaration spells. All declarations of one function or
//! file-scope variable must agree on it (ISO C17 6.2.7p2, 6.7p4), and a `const` object is not modified.
//!
//! Errors: `E0301` redefinition, `E0302` different kind of symbol, `E0303` local declared twice in one
//! scope, `E0304` undeclared identifier, `E0305` invalid type specifiers, `E0306` object of type `void`,
//! `E0307` initialized function, `E0308` function returning a function, `E0309` conflicting types,
//! `E0310` modification of a `const` object.

use std::collections::{HashMap, HashSet};

use yek_ast::visit::{walk_block, walk_expr, walk_initializer, walk_specs, walk_stmt};
use yek_ast::{
    DeclSpecs, Declaration, DeclaratorSuffix, Expr, ExprKind, ExternalDecl, ForInit, FunctionDef,
    Ident, ParamDeclarator, ParamList, PointerLevel, Stmt, StmtKind, TranslationUnit, UnaryOp,
    Visitor,
};
use yek_diagnostics::{Diagnostic, Span};

use crate::symbol::{
    AlreadyDeclared, Namespace, ScopeId, ScopeKind, SymbolId, SymbolKind, SymbolTable,
};
use crate::types::{specs_type, FunctionType, QualType, Type, TypeTable};

/// Result of semantic analysis of one translation unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    /// The symbols found. Filled as far as possible even when there are errors.
    pub symbols: SymbolTable,
    /// The symbol named by each identifier occurrence, keyed by the identifier's span: declarators,
    /// parameter names and uses in expressions. Occurrences that caused an error are absent.
    ///
    /// Spans identify occurrences because every identifier of a parsed file has its own source text.
    pub names: HashMap<Span, SymbolId>,
    /// The types used by the file.
    pub types: TypeTable,
    /// The type of each symbol, as first declared. A symbol whose declaration has no valid type is absent.
    pub symbol_types: HashMap<SymbolId, QualType>,
    /// Semantic errors in source order.
    pub diagnostics: Vec<Diagnostic>,
}

impl Analysis {
    /// True if no diagnostic was reported.
    pub fn is_ok(&self) -> bool {
        self.diagnostics.is_empty()
    }

    /// The symbol that the identifier written at `span` names, if it was declared or resolved.
    pub fn symbol_at(&self, span: Span) -> Option<SymbolId> {
        self.names.get(&span).copied()
    }

    /// The type of a symbol, unless its declaration was invalid.
    pub fn type_of(&self, id: SymbolId) -> Option<QualType> {
        self.symbol_types.get(&id).copied()
    }
}

/// Declares, types and resolves every name of `unit`.
pub(crate) fn resolve(unit: &TranslationUnit) -> Analysis {
    let mut r = Resolver {
        table: SymbolTable::with_file_span(unit.span),
        names: HashMap::new(),
        types: TypeTable::new(),
        symbol_types: HashMap::new(),
        linked: HashMap::new(),
        diagnostics: Vec::new(),
        block_functions: HashMap::new(),
        undeclared: HashSet::new(),
    };
    r.visit_unit(unit);
    // a definition's name is checked after its parameters, which follow it in the source
    r.diagnostics.sort_by_key(|d| d.span.start);
    Analysis {
        symbols: r.table,
        names: r.names,
        types: r.types,
        symbol_types: r.symbol_types,
        diagnostics: r.diagnostics,
    }
}

/// What a declarator declares, decided from its shape.
fn declared_kind(decl: &Declaration, suffixes: &[DeclaratorSuffix]) -> SymbolKind {
    if decl.specs.is_typedef() {
        SymbolKind::Typedef
    } else if matches!(suffixes.first(), Some(DeclaratorSuffix::Function(_))) {
        SymbolKind::Function
    } else {
        SymbolKind::Variable
    }
}

/// First typed declaration of a name with linkage (a function or a file-scope variable).
struct Linked {
    ty: QualType,
    span: Span,
    /// Declared with `()`.
    empty_parens: bool,
}

struct Resolver {
    table: SymbolTable,
    names: HashMap<Span, SymbolId>,
    types: TypeTable,
    symbol_types: HashMap<SymbolId, QualType>,
    /// What later declarations of a name must agree with, block-scope prototypes included.
    linked: HashMap<String, Linked>,
    diagnostics: Vec<Diagnostic>,
    /// First block-scope prototype of each function, by name. It has external linkage, so a later
    /// file-scope declaration of the name must agree with it although it is not in the file scope.
    block_functions: HashMap<String, Span>,
    /// Undeclared names already reported in the current top-level item (each is reported once).
    undeclared: HashSet<String>,
}

impl Resolver {
    fn at_file_scope(&self) -> bool {
        self.table.current_scope() == ScopeId::FILE
    }

    /// Declares `name` in the current scope, applying the redeclaration rules in the module docs.
    /// Returns `None` if the declaration was rejected.
    fn declare(&mut self, name: &Ident, kind: SymbolKind, defines: bool) -> Option<SymbolId> {
        if let Some((previous_kind, previous)) = self.linkage_conflict(name, kind) {
            let d = different_kind(name, kind, previous_kind, previous);
            self.diagnostics.push(d);
            if !self.at_file_scope() {
                return None;
            }
            // at file scope the name is still entered, so that its uses do not cause more errors
        }
        let id = match self.table.insert(&name.name, kind, name.span) {
            Ok(id) => id,
            Err(AlreadyDeclared(id)) => {
                let existing = self.table.symbol(id);
                let previous = existing.first_declaration();
                if existing.kind != kind && !is_object_pair(existing.kind, kind) {
                    let d = different_kind(name, kind, existing.kind, previous);
                    self.diagnostics.push(d);
                    return None;
                }
                let no_linkage = kind == SymbolKind::Parameter
                    || (kind == SymbolKind::Variable && !self.at_file_scope());
                if no_linkage {
                    self.diagnostics.push(declared_twice(name, previous));
                    return None;
                }
                if defines {
                    if let Some(previous) = existing.definition {
                        self.diagnostics.push(redefinition(name, kind, previous));
                        return None;
                    }
                }
                self.table.add_declaration(id, name.span);
                id
            }
        };
        if defines {
            self.table
                .define(id, name.span)
                .expect("redefinition was checked above");
        }
        if kind == SymbolKind::Function && !self.at_file_scope() {
            self.block_functions
                .entry(name.name.clone())
                .or_insert(name.span);
        }
        self.names.insert(name.span, id);
        Some(id)
    }

    /// A function/variable clash between a block-scope prototype and the file scope, which
    /// [`SymbolTable::insert`] cannot see because the two are in different scopes.
    fn linkage_conflict(&self, name: &Ident, kind: SymbolKind) -> Option<(SymbolKind, Span)> {
        if self.at_file_scope() {
            let previous = *self.block_functions.get(&name.name)?;
            let first = self
                .table
                .lookup_current(&name.name, Namespace::Ordinary)
                .is_none();
            (first && kind == SymbolKind::Variable).then_some((SymbolKind::Function, previous))
        } else if kind == SymbolKind::Function {
            let id = self
                .table
                .lookup_in(ScopeId::FILE, &name.name, Namespace::Ordinary)?;
            let file = self.table.symbol(id);
            (file.kind == SymbolKind::Variable).then(|| (file.kind, file.first_declaration()))
        } else {
            None
        }
    }

    /// Records `ty` as the type of the symbol just declared as `name`, and checks it against earlier
    /// declarations of the same function or file-scope variable.
    fn set_type(
        &mut self,
        id: SymbolId,
        name: &Ident,
        ty: Option<QualType>,
        suffixes: &[DeclaratorSuffix],
    ) {
        let Some(ty) = ty else { return };
        self.symbol_types.entry(id).or_insert(ty);
        let has_linkage = match self.table.symbol(id).kind {
            SymbolKind::Function => true,
            SymbolKind::Variable => self.at_file_scope(),
            _ => false,
        };
        if !has_linkage {
            return;
        }
        let new = Linked {
            ty,
            span: name.span,
            empty_parens: matches!(suffixes, [DeclaratorSuffix::Function(p)] if p.params.is_empty()),
        };
        let Some(old) = self.linked.get(&name.name) else {
            self.linked.insert(name.name.clone(), new);
            return;
        };
        // a function/variable clash was already reported as E0302
        let is_function = |q: QualType| matches!(self.types.get(q.ty), Type::Function(_));
        if old.ty != ty && is_function(old.ty) == is_function(ty) {
            let d = conflicting_types(name, &new, old, &self.types);
            self.diagnostics.push(d);
        }
    }

    /// The type spelled by declaration specifiers; `None` after an error.
    fn base_type(&mut self, specs: &DeclSpecs) -> Option<QualType> {
        walk_specs(self, specs);
        match specs_type(specs) {
            Ok(ty) => ty.map(|ty| QualType {
                ty: self.types.intern(ty),
                is_const: specs.is_const(),
            }),
            Err(d) => {
                self.diagnostics.push(*d);
                None
            }
        }
    }

    /// Walks a declarator and returns the type it gives to its name. `None` after an error and for
    /// pointers and arrays, which the parser does not accept before Sprint 00-28.
    fn declarator_type(
        &mut self,
        base: Option<QualType>,
        pointers: &[PointerLevel],
        suffixes: &[DeclaratorSuffix],
    ) -> Option<QualType> {
        let params = self.suffixes(suffixes);
        if !pointers.is_empty() {
            return None;
        }
        match suffixes {
            [] => base,
            [DeclaratorSuffix::Function(p)] => self.function_type(base, params, p.variadic),
            [DeclaratorSuffix::Function(_), DeclaratorSuffix::Function(second), ..] => {
                self.diagnostics.push(returns_function(second.span));
                None
            }
            _ => None,
        }
    }

    fn function_type(
        &mut self,
        ret: Option<QualType>,
        params: Option<Vec<QualType>>,
        variadic: bool,
    ) -> Option<QualType> {
        let ty = Type::Function(FunctionType {
            ret: ret?.ty,
            params: params?.iter().map(|p| p.ty).collect(),
            variadic,
        });
        Some(QualType::unqualified(self.types.intern(ty)))
    }

    /// Walks declarator suffixes: array sizes are expressions, a parameter list is a prototype scope.
    /// Returns the parameter types of the last list, if it is valid.
    fn suffixes(&mut self, suffixes: &[DeclaratorSuffix]) -> Option<Vec<QualType>> {
        let mut params = None;
        for s in suffixes {
            match s {
                DeclaratorSuffix::Array { size, .. } => {
                    if let Some(e) = size {
                        self.visit_expr(e);
                    }
                }
                DeclaratorSuffix::Function(p) => {
                    self.table.push_scope(ScopeKind::Prototype, p.span);
                    params = self.params(p);
                    self.table.pop_scope();
                }
            }
        }
        params
    }

    /// Declares the named parameters in the current scope and returns the type of every parameter, or
    /// `None` if one of them is invalid. `(void)` has no parameters.
    fn params(&mut self, list: &ParamList) -> Option<Vec<QualType>> {
        if list.is_void() && !list.variadic {
            return Some(Vec::new());
        }
        let mut types = Some(Vec::new());
        for p in &list.params {
            let base = self.base_type(&p.specs);
            let (mut ty, name) = match &p.declarator {
                Some(ParamDeclarator::Named(d)) => (
                    self.declarator_type(base, &d.pointers, &d.suffixes),
                    Some(&d.name),
                ),
                Some(ParamDeclarator::Abstract(a)) => {
                    (self.declarator_type(base, &a.pointers, &a.suffixes), None)
                }
                None => (base, None),
            };
            if self.is_void(ty) {
                self.diagnostics.push(void_parameter(name, p.span));
                ty = None;
            }
            if let Some(name) = name {
                if let Some(id) = self.declare(name, SymbolKind::Parameter, false) {
                    self.set_type(id, name, ty, &[]);
                }
            }
            types = types.zip(ty).map(|(mut all, ty)| {
                all.push(ty);
                all
            });
        }
        types
    }

    fn is_void(&self, ty: Option<QualType>) -> bool {
        ty.is_some_and(|q| *self.types.get(q.ty) == Type::Void)
    }

    /// Reports `target` if it names a `const` object and is about to be modified. Only a plain name can
    /// be an lvalue so far; other operands are checked by type checking (Sprint 00-15).
    fn check_modifiable(&mut self, target: &Expr) {
        let mut inner = target;
        while let ExprKind::Paren(e) = &inner.kind {
            inner = e;
        }
        let Some(&id) = self.names.get(&inner.span) else {
            return;
        };
        if self.symbol_types.get(&id).is_some_and(|q| q.is_const) {
            let sym = self.table.symbol(id);
            let d = modifies_const(&sym.name, sym.kind, inner.span, sym.first_declaration());
            self.diagnostics.push(d);
        }
    }

    /// Binds the identifier `name` used at `span`; `called` selects the wording of the error.
    fn use_name(&mut self, name: &str, span: Span, called: bool) {
        if let Some(id) = self.table.lookup(name, Namespace::Ordinary) {
            self.names.insert(span, id);
        } else if self.undeclared.insert(name.to_owned()) {
            self.diagnostics.push(undeclared(name, span, called));
        }
    }
}

impl Visitor for Resolver {
    fn visit_unit(&mut self, unit: &TranslationUnit) {
        for item in &unit.items {
            self.undeclared.clear();
            match item {
                ExternalDecl::Function(f) => self.visit_function(f),
                ExternalDecl::Declaration(d) => self.visit_declaration(d),
            }
        }
    }

    fn visit_function(&mut self, f: &FunctionDef) {
        let ret = self.base_type(&f.specs);
        let name = &f.declarator.name;
        // declared before its body, so the body can call it (recursion)
        let id = self.declare(name, SymbolKind::Function, true);
        let start = f.params().map_or(f.body.span, |p| p.span);
        self.table
            .push_scope(ScopeKind::Function, start.merge(f.body.span));
        if let Some(p) = f.params() {
            let params = self.params(p);
            // the parser accepts a body only after a plain `name(params)`
            let ty = self.function_type(ret, params, p.variadic);
            if let Some(id) = id {
                self.set_type(id, name, ty, &f.declarator.suffixes);
            }
        }
        walk_block(self, &f.body);
        self.table.pop_scope();
    }

    fn visit_declaration(&mut self, d: &Declaration) {
        let base = self.base_type(&d.specs);
        for init in &d.declarators {
            let declarator = &init.declarator;
            let name = &declarator.name;
            let mut ty = self.declarator_type(base, &declarator.pointers, &declarator.suffixes);
            let kind = declared_kind(d, &declarator.suffixes);
            // a local variable is always a definition; at file scope only an initializer makes one
            let defines =
                kind == SymbolKind::Variable && (init.init.is_some() || !self.at_file_scope());
            if kind == SymbolKind::Variable && self.is_void(ty) {
                self.diagnostics.push(void_variable(name));
                ty = None;
            }
            if let Some(id) = self.declare(name, kind, defines) {
                self.set_type(id, name, ty, &declarator.suffixes);
            }
            if let Some(i) = &init.init {
                if kind == SymbolKind::Function {
                    self.diagnostics.push(initialized_function(name, i.span));
                }
                walk_initializer(self, i);
            }
        }
    }

    fn visit_stmt(&mut self, s: &Stmt) {
        let scope = match &s.kind {
            StmtKind::Compound(_) => ScopeKind::Block,
            StmtKind::For {
                init: ForInit::Decl(_),
                ..
            } => ScopeKind::For,
            _ => return walk_stmt(self, s),
        };
        self.table.push_scope(scope, s.span);
        walk_stmt(self, s);
        self.table.pop_scope();
    }

    fn visit_expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Ident(name) => self.use_name(name, e.span, false),
            ExprKind::Call { callee, args } => {
                match &callee.kind {
                    ExprKind::Ident(name) => self.use_name(name, callee.span, true),
                    _ => self.visit_expr(callee),
                }
                args.iter().for_each(|a| self.visit_expr(a));
            }
            // `a + b + c + ...` nests to the left; walk it with a loop so that long chains do not
            // use one stack frame per operator
            ExprKind::Binary { .. } => {
                let mut right = Vec::new();
                let mut left = e;
                while let ExprKind::Binary { lhs, rhs, .. } = &left.kind {
                    right.push(rhs);
                    left = lhs;
                }
                self.visit_expr(left);
                right.into_iter().rev().for_each(|r| self.visit_expr(r));
            }
            ExprKind::Assign { lhs: target, .. }
            | ExprKind::Unary {
                op: UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec,
                operand: target,
            } => {
                walk_expr(self, e);
                self.check_modifiable(target);
            }
            _ => walk_expr(self, e),
        }
    }
}

/// True for a parameter and a variable: both are objects, so reusing the name in one scope is a
/// duplicate declaration (`E0303`), not a different kind of symbol.
fn is_object_pair(a: SymbolKind, b: SymbolKind) -> bool {
    let object = |k| matches!(k, SymbolKind::Variable | SymbolKind::Parameter);
    object(a) && object(b)
}

/// `E0301`: a second definition of `name`.
fn redefinition(name: &Ident, kind: SymbolKind, previous: Span) -> Diagnostic {
    let what = match kind {
        SymbolKind::Function => "function",
        _ => "variable",
    };
    Diagnostic::error(format!("redefinition of {what} `{}`", name.name), name.span)
        .with_code("E0301")
        .with_label("redefined here")
        .with_secondary(previous, "previous definition here")
}

/// `E0302`: `name` was declared as one kind of symbol and is now declared as another.
fn different_kind(name: &Ident, kind: SymbolKind, previous: SymbolKind, at: Span) -> Diagnostic {
    Diagnostic::error(
        format!("`{}` redeclared as a different kind of symbol", name.name),
        name.span,
    )
    .with_code("E0302")
    .with_label(format!("declared here as {}", kind.describe()))
    .with_secondary(
        at,
        format!("previously declared as {}", previous.describe()),
    )
}

/// `E0303`: a local variable or parameter declared twice in one scope.
fn declared_twice(name: &Ident, previous: Span) -> Diagnostic {
    Diagnostic::error(
        format!("`{}` is already declared in this scope", name.name),
        name.span,
    )
    .with_code("E0303")
    .with_label("declared again here")
    .with_secondary(previous, "previous declaration here")
}

/// `E0304`: no declaration of `name` is visible.
fn undeclared(name: &str, span: Span, called: bool) -> Diagnostic {
    if called {
        Diagnostic::error(format!("call to undeclared function `{name}`"), span)
            .with_code("E0304")
            .with_label("not declared before this call")
            .with_note(
                "implicit function declarations are not supported by yekc (see docs/c-subset.md, DECL-09)",
            )
    } else {
        Diagnostic::error(format!("use of undeclared identifier `{name}`"), span)
            .with_code("E0304")
            .with_label("not declared in this scope")
    }
}

/// `E0306`: a variable of type `void`.
fn void_variable(name: &Ident) -> Diagnostic {
    Diagnostic::error(
        format!("variable `{}` has type `void`", name.name),
        name.span,
    )
    .with_code("E0306")
    .with_label("`void` has no values")
}

/// `E0306`: a `void` parameter other than the one in `(void)`.
fn void_parameter(name: Option<&Ident>, span: Span) -> Diagnostic {
    let message = match name {
        Some(name) => format!("parameter `{}` has type `void`", name.name),
        None => "parameter has type `void`".to_owned(),
    };
    Diagnostic::error(message, span)
        .with_code("E0306")
        .with_label("`void` has no values")
        .with_note("only a lone, unnamed, unqualified `void` means \"no parameters\"")
}

/// `E0307`: `int f(void) = 1;`
fn initialized_function(name: &Ident, init: Span) -> Diagnostic {
    Diagnostic::error(
        format!("function `{}` cannot have an initializer", name.name),
        init,
    )
    .with_code("E0307")
    .with_label("only objects can be initialized")
    .with_secondary(name.span, "declared here as a function")
}

/// `E0308`: `int f(void)(void);`
fn returns_function(second: Span) -> Diagnostic {
    Diagnostic::error("a function cannot return a function", second)
        .with_code("E0308")
        .with_label("second parameter list")
}

/// `E0309`: declarations of one function or variable disagree on its type.
fn conflicting_types(name: &Ident, new: &Linked, old: &Linked, types: &TypeTable) -> Diagnostic {
    let d = Diagnostic::error(format!("conflicting types for `{}`", name.name), new.span)
        .with_code("E0309")
        .with_label(format!("declared here as `{}`", types.display(new.ty)))
        .with_secondary(
            old.span,
            format!("previously declared as `{}`", types.display(old.ty)),
        );
    if new.empty_parens || old.empty_parens {
        d.with_note("`()` means `(void)` in yekc (see docs/c-subset.md, DECL-09)")
    } else {
        d
    }
}

/// `E0310`: assignment, `++` or `--` on a `const` object.
fn modifies_const(name: &str, kind: SymbolKind, span: Span, declared: Span) -> Diagnostic {
    let what = match kind {
        SymbolKind::Parameter => "parameter",
        _ => "variable",
    };
    Diagnostic::error(format!("cannot modify const {what} `{name}`"), span)
        .with_code("E0310")
        .with_label("modified here")
        .with_secondary(declared, "declared `const` here")
}

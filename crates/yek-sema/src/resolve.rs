//! Scope management and name resolution. (File scope: Sprint 00-12; everything else: Sprint 00-13)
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
//! Errors: `E0301` redefinition, `E0302` different kind of symbol, `E0303` local declared twice in one
//! scope, `E0304` undeclared identifier.

use std::collections::{HashMap, HashSet};

use yek_ast::visit::{walk_block, walk_expr, walk_initializer, walk_specs, walk_stmt};
use yek_ast::{
    Declaration, DeclaratorSuffix, Expr, ExprKind, ExternalDecl, ForInit, FunctionDef, Ident,
    ParamDeclarator, ParamList, Stmt, StmtKind, TranslationUnit, Visitor,
};
use yek_diagnostics::{Diagnostic, Span};

use crate::symbol::{
    AlreadyDeclared, Namespace, ScopeId, ScopeKind, SymbolId, SymbolKind, SymbolTable,
};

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
}

/// Declares and resolves every name of `unit`.
pub(crate) fn resolve(unit: &TranslationUnit) -> Analysis {
    let mut r = Resolver {
        table: SymbolTable::with_file_span(unit.span),
        names: HashMap::new(),
        diagnostics: Vec::new(),
        block_functions: HashMap::new(),
        undeclared: HashSet::new(),
    };
    r.visit_unit(unit);
    Analysis {
        symbols: r.table,
        names: r.names,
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

struct Resolver {
    table: SymbolTable,
    names: HashMap<Span, SymbolId>,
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

    /// Walks declarator suffixes: array sizes are expressions, a parameter list is a prototype scope.
    fn suffixes(&mut self, suffixes: &[DeclaratorSuffix]) {
        for s in suffixes {
            match s {
                DeclaratorSuffix::Array { size, .. } => {
                    if let Some(e) = size {
                        self.visit_expr(e);
                    }
                }
                DeclaratorSuffix::Function(p) => {
                    self.table.push_scope(ScopeKind::Prototype, p.span);
                    self.params(p);
                    self.table.pop_scope();
                }
            }
        }
    }

    /// Declares the named parameters in the current scope.
    fn params(&mut self, list: &ParamList) {
        for p in &list.params {
            walk_specs(self, &p.specs);
            match &p.declarator {
                Some(ParamDeclarator::Named(d)) => {
                    self.suffixes(&d.suffixes);
                    self.declare(&d.name, SymbolKind::Parameter, false);
                }
                Some(ParamDeclarator::Abstract(a)) => self.suffixes(&a.suffixes),
                None => {}
            }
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
        walk_specs(self, &f.specs);
        // declared before its body, so the body can call it (recursion)
        self.declare(&f.declarator.name, SymbolKind::Function, true);
        let start = f.params().map_or(f.body.span, |p| p.span);
        self.table
            .push_scope(ScopeKind::Function, start.merge(f.body.span));
        if let Some(p) = f.params() {
            self.params(p);
        }
        walk_block(self, &f.body);
        self.table.pop_scope();
    }

    fn visit_declaration(&mut self, d: &Declaration) {
        walk_specs(self, &d.specs);
        for init in &d.declarators {
            let declarator = &init.declarator;
            self.suffixes(&declarator.suffixes);
            let kind = declared_kind(d, &declarator.suffixes);
            // a local variable is always a definition; at file scope only an initializer makes one
            let defines =
                kind == SymbolKind::Variable && (init.init.is_some() || !self.at_file_scope());
            self.declare(&declarator.name, kind, defines);
            if let Some(i) = &init.init {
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

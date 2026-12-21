//! The file-scope pass: enters every top-level name into a [`SymbolTable`]. (Sprint 00-12)
//!
//! Rules applied (ISO C17 6.7p3, 6.9p3, 6.9.2), all at file scope:
//! - A function may be declared any number of times (prototypes) and defined once.
//! - A file-scope variable may be declared any number of times (tentative definitions, `int x; int x;`)
//!   and initialized once.
//! - A `typedef` name may be declared again (C11 allows repeating a typedef of the same type).
//! - One name cannot be two kinds of thing: a function and a variable named `x` is an error.
//!
//! Errors:
//! - `E0301` redefinition (second function body, second initializer).
//! - `E0302` a name redeclared as a different kind of symbol.
//!
//! Whether the declarations agree on their *types* (`int f(void);` then `long f(void) {}`) is checked
//! by the type system (Sprints 00-14 and 00-16). Names inside function bodies and parameter lists are
//! entered by scope management (Sprint 00-13).

use yek_ast::{Declaration, DeclaratorSuffix, ExternalDecl, FunctionDef, Ident, TranslationUnit};
use yek_diagnostics::{Diagnostic, Span};

use crate::symbol::{AlreadyDeclared, SymbolId, SymbolKind, SymbolTable};

/// Result of semantic analysis of one translation unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    /// The symbols found. Filled as far as possible even when there are errors.
    pub symbols: SymbolTable,
    /// Semantic errors in source order of the declaration that caused them.
    pub diagnostics: Vec<Diagnostic>,
}

impl Analysis {
    /// True if no diagnostic was reported.
    pub fn is_ok(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

/// Enters every function, prototype, file-scope variable and typedef name of `unit` into a new
/// [`SymbolTable`] (file scope only) and reports redefinitions and kind conflicts.
pub fn collect_file_scope(unit: &TranslationUnit) -> Analysis {
    let mut c = Collector {
        table: SymbolTable::with_file_span(unit.span),
        diagnostics: Vec::new(),
    };
    for item in &unit.items {
        match item {
            ExternalDecl::Function(f) => c.function(f),
            ExternalDecl::Declaration(d) => c.declaration(d),
        }
    }
    Analysis {
        symbols: c.table,
        diagnostics: c.diagnostics,
    }
}

/// What a top-level declarator declares, decided from its shape.
pub fn declared_kind(decl: &Declaration, suffixes: &[DeclaratorSuffix]) -> SymbolKind {
    if decl.specs.is_typedef() {
        SymbolKind::Typedef
    } else if matches!(suffixes.first(), Some(DeclaratorSuffix::Function(_))) {
        SymbolKind::Function
    } else {
        SymbolKind::Variable
    }
}

struct Collector {
    table: SymbolTable,
    diagnostics: Vec<Diagnostic>,
}

impl Collector {
    fn function(&mut self, f: &FunctionDef) {
        self.declare(&f.declarator.name, SymbolKind::Function, true);
    }

    fn declaration(&mut self, d: &Declaration) {
        for init in &d.declarators {
            let kind = declared_kind(d, &init.declarator.suffixes);
            // only an initialized variable is a definition here; a typedef or prototype never is
            let defines = kind == SymbolKind::Variable && init.init.is_some();
            self.declare(&init.declarator.name, kind, defines);
        }
    }

    /// Declares `name` at file scope, applying the redeclaration rules in the module docs.
    fn declare(&mut self, name: &Ident, kind: SymbolKind, defines: bool) -> Option<SymbolId> {
        let id = match self.table.insert(&name.name, kind, name.span) {
            Ok(id) => id,
            Err(AlreadyDeclared(id)) => {
                let existing = self.table.symbol(id);
                if existing.kind != kind {
                    let d = different_kind(name, kind, existing.kind, existing.first_declaration());
                    self.diagnostics.push(d);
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
        Some(id)
    }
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

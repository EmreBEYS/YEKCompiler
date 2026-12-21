//! Symbol tables, scopes, type system and type checking. (Sprints 00-12..00-17)
//!
//! Sprint 00-12 adds the **symbol table** ([`symbol`]): symbols and the scope tree with name spaces,
//! shadowing-aware lookup and a text dump; and the **file-scope pass** ([`collect`]) that enters every
//! function, prototype and file-scope variable and reports redefinitions (`E0301`) and names redeclared
//! as a different kind of symbol (`E0302`).
//!
//! [`analyze`] is the entry point the driver calls; later sprints extend it with block and parameter
//! scopes (00-13), types (00-14), type checking (00-15) and function semantics (00-16).
//!
//! See `docs/sema.md` for the design and the error codes (`E03xx`).

pub mod collect;
pub mod symbol;

pub use collect::{collect_file_scope, Analysis};
pub use symbol::{
    AlreadyDeclared, Namespace, Scope, ScopeId, ScopeKind, Symbol, SymbolId, SymbolKind,
    SymbolTable,
};

use yek_ast::TranslationUnit;

/// Runs semantic analysis on a parsed translation unit. In Sprint 00-12 this is the file-scope pass
/// ([`collect_file_scope`]).
pub fn analyze(unit: &TranslationUnit) -> Analysis {
    collect_file_scope(unit)
}

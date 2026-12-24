//! Symbol tables, scopes, type system and type checking. (Sprints 00-12..00-17)
//!
//! - [`symbol`] (Sprint 00-12): the symbol table, a scope tree with name spaces, shadowing-aware lookup
//!   and a text dump.
//! - [`resolve`] (Sprints 00-12 and 00-13): one walk that declares every name in its scope and binds
//!   every identifier to its declaration. It reports redefinitions (`E0301`), names redeclared as a
//!   different kind of symbol (`E0302`), locals declared twice (`E0303`) and undeclared names (`E0304`).
//! - [`types`] (Sprint 00-14): the integer types, `void` and function types, their layout, and the
//!   meaning of type specifiers. The [`resolve`] walk gives every symbol its type (`E0305`..`E0310`).
//!
//! [`analyze`] is the entry point the driver calls; later sprints extend it with type checking
//! (00-15) and function semantics (00-16).
//!
//! See `docs/sema.md` for the design and the error codes (`E03xx`).

pub mod resolve;
pub mod symbol;
pub mod types;

pub use resolve::Analysis;
pub use symbol::{
    AlreadyDeclared, Namespace, Scope, ScopeId, ScopeKind, Symbol, SymbolId, SymbolKind,
    SymbolTable,
};
pub use types::{
    int_literal_type, DataModel, FunctionType, IntType, QualType, Type, TypeId, TypeTable,
};

use yek_ast::TranslationUnit;

/// Runs semantic analysis on a parsed translation unit: declares, types and resolves every
/// name.
pub fn analyze(unit: &TranslationUnit) -> Analysis {
    resolve::resolve(unit)
}

//! Symbol tables, scopes, type system and type checking. (Sprints 00-12..00-17)
//!
//! - [`symbol`] (Sprint 00-12): the symbol table, a scope tree with name spaces, shadowing-aware lookup
//!   and a text dump.
//! - [`resolve`] (Sprints 00-12 and 00-13): one walk that declares every name in its scope and binds
//!   every identifier to its declaration. It reports redefinitions (`E0301`), names redeclared as a
//!   different kind of symbol (`E0302`), locals declared twice (`E0303`) and undeclared names (`E0304`).
//! - [`types`] (Sprint 00-14): the integer types, `void` and function types, their layout, and the
//!   meaning of type specifiers. The [`resolve`] walk gives every symbol its type (`E0305`..`E0309`).
//! - [`check`] (Sprint 00-15): the type of every expression, and the operands, calls, assignments and
//!   initializers that C does not allow (`E0305`, `E0310`..`E0320`). Also (Sprint 00-16) `return`, `break`,
//!   `continue`, the parameters of definitions and the type of `main` (`E0321`..`E0325`).
//! - [`consteval`] (Sprint 00-15): the value of integer constant expressions.
//!
//! [`analyze`] is the entry point the driver calls.
//!
//! See `docs/sema.md` for the design and the error codes (`E03xx`).

pub mod check;
pub mod consteval;
pub mod resolve;
pub mod symbol;
pub mod types;

pub use consteval::{ConstError, ConstErrorKind};
pub use resolve::Analysis;
pub use symbol::{
    AlreadyDeclared, Namespace, Scope, ScopeId, ScopeKind, Symbol, SymbolId, SymbolKind,
    SymbolTable,
};
pub use types::{
    int_literal_type, DataModel, FunctionType, IntType, QualType, Type, TypeId, TypeTable,
};

use yek_ast::TranslationUnit;

/// Runs semantic analysis on a parsed translation unit for a target with the given data model: declares,
/// types and resolves every name, then checks every expression
/// and function body.
pub fn analyze(unit: &TranslationUnit, model: DataModel) -> Analysis {
    let mut analysis = resolve::resolve(unit, model);
    check::check(unit, &mut analysis);
    analysis.diagnostics.sort_by_key(|d| d.span.start);
    analysis
}

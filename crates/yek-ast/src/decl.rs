//! Declarations, declarators and type syntax.
//!
//! These types describe what was *written*. `long long long` or `short char` parse fine here;
//! the semantic stage validates specifier combinations (Sprint 00-14).

use crate::expr::Expr;
use crate::stmt::Block;
use crate::{Ident, Span};

/// A value with its source location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spanned<T> {
    /// The value.
    pub node: T,
    /// Where it was written.
    pub span: Span,
}

/// `storage_class_specifier` (only those in scope; `auto`/`register` are rejected by the parser).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageClass {
    /// `typedef`
    Typedef,
    /// `extern`
    Extern,
    /// `static`
    Static,
}

/// `type_specifier`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeSpecifier {
    /// `void`
    Void,
    /// `char`
    Char,
    /// `short`
    Short,
    /// `int`
    Int,
    /// `long` (may appear twice)
    Long,
    /// `signed`
    Signed,
    /// `unsigned`
    Unsigned,
    /// `_Bool`
    Bool,
    /// `struct ...`
    Struct(StructSpec),
    /// `enum ...`
    Enum(EnumSpec),
    /// A name introduced by `typedef`.
    TypedefName(Ident),
}

/// `type_qualifier` (only `const` is in scope).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeQualifier {
    /// `const`
    Const,
}

/// `declaration_specifiers` or `specifier_qualifier_list`, in source order.
///
/// A `type_name` and a struct member use the same type with `storage` empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeclSpecs {
    /// Storage classes written (the grammar allows any number; sema allows at most one).
    pub storage: Vec<Spanned<StorageClass>>,
    /// Type specifiers written.
    pub types: Vec<Spanned<TypeSpecifier>>,
    /// Qualifiers written.
    pub qualifiers: Vec<Spanned<TypeQualifier>>,
    /// All specifiers together.
    pub span: Span,
}

impl DeclSpecs {
    /// True if `const` was written.
    pub fn is_const(&self) -> bool {
        !self.qualifiers.is_empty()
    }

    /// True if `typedef` was written.
    pub fn is_typedef(&self) -> bool {
        self.storage.iter().any(|s| s.node == StorageClass::Typedef)
    }
}

/// `struct_specifier`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructSpec {
    /// The tag, if any.
    pub tag: Option<Ident>,
    /// `Some` when a body was written (a definition), `None` for a reference like `struct S`.
    pub members: Option<Vec<StructMember>>,
    /// The whole specifier.
    pub span: Span,
}

/// `struct_declaration`: `int a, *b;`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructMember {
    /// Shared type specifiers.
    pub specs: DeclSpecs,
    /// One or more declarators.
    pub declarators: Vec<Declarator>,
    /// The whole member declaration including `;`.
    pub span: Span,
}

/// `enum_specifier`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumSpec {
    /// The tag, if any.
    pub tag: Option<Ident>,
    /// `Some` when a body was written, `None` for a reference like `enum E`.
    pub enumerators: Option<Vec<Enumerator>>,
    /// The whole specifier.
    pub span: Span,
}

/// `IDENT [= constant_expr]`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enumerator {
    /// The constant's name.
    pub name: Ident,
    /// Explicit value, if written.
    pub value: Option<Expr>,
    /// Name through value.
    pub span: Span,
}

/// One `*` of a `pointer`, with the qualifiers written after it (`* const`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointerLevel {
    /// Qualifiers applying to the pointer itself.
    pub qualifiers: Vec<Spanned<TypeQualifier>>,
    /// The `*` and its qualifiers.
    pub span: Span,
}

/// `declarator_suffix`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclaratorSuffix {
    /// `[size]` or `[]`.
    Array {
        /// Constant size expression, if written.
        size: Option<Box<Expr>>,
        /// `[` through `]`.
        span: Span,
    },
    /// `(params)`; `f()` has an empty parameter list (the subset is prototype style, DECL-09).
    Function(ParamList),
}

impl DeclaratorSuffix {
    /// Source location of the suffix.
    pub fn span(&self) -> Span {
        match self {
            DeclaratorSuffix::Array { span, .. } => *span,
            DeclaratorSuffix::Function(p) => p.span,
        }
    }
}

/// `'(' [parameter_list] ')'`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamList {
    /// Parameters in order.
    pub params: Vec<Parameter>,
    /// A trailing `, ...` was written.
    pub variadic: bool,
    /// `(` through `)`.
    pub span: Span,
}

impl ParamList {
    /// True for exactly `(void)`: one unnamed parameter whose only type is `void`.
    pub fn is_void(&self) -> bool {
        match self.params.as_slice() {
            [p] => {
                p.declarator.is_none()
                    && p.specs.types.len() == 1
                    && p.specs.types[0].node == TypeSpecifier::Void
                    && !p.specs.is_const()
            }
            _ => false,
        }
    }
}

/// `parameter_declaration`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    /// Type specifiers.
    pub specs: DeclSpecs,
    /// Named, abstract (`int *`) or absent (`int`).
    pub declarator: Option<ParamDeclarator>,
    /// The whole parameter.
    pub span: Span,
}

/// The declarator of a parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamDeclarator {
    /// `int *p`
    Named(Declarator),
    /// `int *` or `int [3]`
    Abstract(AbstractDeclarator),
}

/// `declarator`: pointers, a name, then array/function suffixes.
///
/// There are no parenthesised declarators in this grammar, so this flat shape is complete.
/// Reading order: the name, then `suffixes` left to right, then `pointers` (the base type being
/// pointed to is outermost): `int *a[3]` is "array of 3 pointer to int".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declarator {
    /// `*` levels, outermost (leftmost) first.
    pub pointers: Vec<PointerLevel>,
    /// The declared name.
    pub name: Ident,
    /// Array and function suffixes, left to right.
    pub suffixes: Vec<DeclaratorSuffix>,
    /// The whole declarator.
    pub span: Span,
}

/// `abstract_declarator`: a declarator without a name (casts, `sizeof`, unnamed parameters).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AbstractDeclarator {
    /// `*` levels.
    pub pointers: Vec<PointerLevel>,
    /// Suffixes.
    pub suffixes: Vec<DeclaratorSuffix>,
    /// The whole declarator.
    pub span: Span,
}

/// `type_name`: used by casts and `sizeof`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeName {
    /// Specifiers and qualifiers.
    pub specs: DeclSpecs,
    /// Pointer/array part, if any.
    pub declarator: Option<AbstractDeclarator>,
    /// The whole type name.
    pub span: Span,
}

/// `initializer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Initializer {
    /// Expression or brace list.
    pub kind: InitializerKind,
    /// The whole initializer.
    pub span: Span,
}

/// Shape of an initializer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitializerKind {
    /// `= expr`
    Expr(Expr),
    /// `= { a, b, c }` (positional; a trailing comma is not recorded).
    List(Vec<Initializer>),
}

/// `init_declarator`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitDeclarator {
    /// The declared entity.
    pub declarator: Declarator,
    /// Initializer, if written.
    pub init: Option<Initializer>,
    /// Declarator through initializer.
    pub span: Span,
}

/// `declaration`: `int a = 1, *b;`. With no declarators it only introduces a type (`struct S {...};`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// Shared specifiers.
    pub specs: DeclSpecs,
    /// Declared entities; may be empty.
    pub declarators: Vec<InitDeclarator>,
    /// Through the terminating `;`.
    pub span: Span,
}

/// `function_definition`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionDef {
    /// Return type specifiers.
    pub specs: DeclSpecs,
    /// Name, return-type pointers and the parameter list (a [`DeclaratorSuffix::Function`]).
    pub declarator: Declarator,
    /// The body.
    pub body: Block,
    /// The whole definition.
    pub span: Span,
}

impl FunctionDef {
    /// The parameter list, if the declarator has a function suffix (the parser guarantees it).
    pub fn params(&self) -> Option<&ParamList> {
        self.declarator.suffixes.iter().find_map(|s| match s {
            DeclaratorSuffix::Function(p) => Some(p),
            DeclaratorSuffix::Array { .. } => None,
        })
    }
}

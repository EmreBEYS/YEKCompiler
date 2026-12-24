//! The type system: types, their layout, and the meaning of type specifiers. (Sprint 00-14)
//!
//! - Types are interned in a [`TypeTable`] and named by [`TypeId`], so two types are the same exactly
//!   when their ids are equal. A [`QualType`] adds the `const` qualifier.
//! - In this sprint a type is `void`, an integer type or a function type. Pointers and arrays arrive in
//!   Sprint 00-28, structs and enums in Sprint 00-29.
//! - Sizes depend on the target's [`DataModel`] (docs/c-subset.md, section 3); type identity does not:
//!   `int` and `long` are different types even where both have 32 bits.

use std::collections::HashMap;

use yek_ast::{DeclSpecs, IntLit, IntRadix, TypeSpecifier};
use yek_diagnostics::Diagnostic;

/// Integer sizes of a target (docs/c-subset.md, section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataModel {
    /// Linux and macOS: `long` has 64 bits.
    Lp64,
    /// Windows: `long` has 32 bits.
    Llp64,
}

impl DataModel {
    /// The model of the machine the compiler runs on, the only target until Sprint 00-25.
    pub fn host() -> DataModel {
        if cfg!(windows) {
            DataModel::Llp64
        } else {
            DataModel::Lp64
        }
    }

    /// The type of `sizeof`.
    pub fn size_t(self) -> IntType {
        match self {
            DataModel::Lp64 => IntType::ULong,
            DataModel::Llp64 => IntType::ULongLong,
        }
    }
}

/// An integer type (ISO C17 6.2.5), ordered as in C's lists: by rank, signed before unsigned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntType {
    /// `_Bool`
    Bool,
    /// `char`: signed on every target, but a type of its own.
    Char,
    /// `signed char`
    SChar,
    /// `unsigned char`
    UChar,
    /// `short`
    Short,
    /// `unsigned short`
    UShort,
    /// `int`
    Int,
    /// `unsigned int`
    UInt,
    /// `long`
    Long,
    /// `unsigned long`
    ULong,
    /// `long long`
    LongLong,
    /// `unsigned long long`
    ULongLong,
}

impl IntType {
    /// Every integer type.
    pub const ALL: [IntType; 12] = [
        IntType::Bool,
        IntType::Char,
        IntType::SChar,
        IntType::UChar,
        IntType::Short,
        IntType::UShort,
        IntType::Int,
        IntType::UInt,
        IntType::Long,
        IntType::ULong,
        IntType::LongLong,
        IntType::ULongLong,
    ];

    /// The C spelling, e.g. `unsigned long`.
    pub fn as_str(self) -> &'static str {
        match self {
            IntType::Bool => "_Bool",
            IntType::Char => "char",
            IntType::SChar => "signed char",
            IntType::UChar => "unsigned char",
            IntType::Short => "short",
            IntType::UShort => "unsigned short",
            IntType::Int => "int",
            IntType::UInt => "unsigned int",
            IntType::Long => "long",
            IntType::ULong => "unsigned long",
            IntType::LongLong => "long long",
            IntType::ULongLong => "unsigned long long",
        }
    }

    /// True if the type can hold negative values.
    pub fn is_signed(self) -> bool {
        matches!(
            self,
            IntType::Char
                | IntType::SChar
                | IntType::Short
                | IntType::Int
                | IntType::Long
                | IntType::LongLong
        )
    }

    /// Conversion rank (ISO C17 6.3.1.1p1): larger is higher.
    fn rank(self) -> u8 {
        match self {
            IntType::Bool => 0,
            IntType::Char | IntType::SChar | IntType::UChar => 1,
            IntType::Short | IntType::UShort => 2,
            IntType::Int | IntType::UInt => 3,
            IntType::Long | IntType::ULong => 4,
            IntType::LongLong | IntType::ULongLong => 5,
        }
    }

    /// Integer promotion (ISO C17 6.3.1.1p2). Every type below `int` fits in `int`.
    pub fn promoted(self) -> IntType {
        if self.rank() < IntType::Int.rank() {
            IntType::Int
        } else {
            self
        }
    }

    /// The unsigned type of a promoted type.
    fn to_unsigned(self) -> IntType {
        match self {
            IntType::Int => IntType::UInt,
            IntType::Long => IntType::ULong,
            IntType::LongLong => IntType::ULongLong,
            other => other,
        }
    }

    /// The common type of two operands: the usual arithmetic conversions (ISO C17 6.3.1.8).
    pub fn common(self, other: IntType, model: DataModel) -> IntType {
        let (a, b) = (self.promoted(), other.promoted());
        if a.is_signed() == b.is_signed() {
            return if a.rank() >= b.rank() { a } else { b };
        }
        let (signed, unsigned) = if a.is_signed() { (a, b) } else { (b, a) };
        if unsigned.rank() >= signed.rank() {
            unsigned
        } else if signed.size(model) > unsigned.size(model) {
            signed
        } else {
            signed.to_unsigned()
        }
    }

    /// Converts a value to this type (ISO C17 6.3.1.2, 6.3.1.3). A value that does not fit a signed type
    /// wraps around, which is this compiler's implementation-defined choice.
    pub fn convert(self, value: i128, model: DataModel) -> i128 {
        if self == IntType::Bool {
            return i128::from(value != 0);
        }
        let modulus = 1 << (8 * self.size(model));
        let wrapped = value.rem_euclid(modulus);
        if wrapped > self.max_value(model) {
            wrapped - modulus
        } else {
            wrapped
        }
    }

    /// Size in bytes; also the alignment.
    pub fn size(self, model: DataModel) -> u32 {
        match self {
            IntType::Bool | IntType::Char | IntType::SChar | IntType::UChar => 1,
            IntType::Short | IntType::UShort => 2,
            IntType::Int | IntType::UInt => 4,
            IntType::Long | IntType::ULong => match model {
                DataModel::Lp64 => 8,
                DataModel::Llp64 => 4,
            },
            IntType::LongLong | IntType::ULongLong => 8,
        }
    }

    /// Smallest value.
    pub fn min_value(self, model: DataModel) -> i128 {
        if self.is_signed() {
            -(1 << (8 * self.size(model) - 1))
        } else {
            0
        }
    }

    /// Largest value.
    pub fn max_value(self, model: DataModel) -> i128 {
        let bits = 8 * self.size(model);
        match self {
            IntType::Bool => 1,
            _ if self.is_signed() => (1 << (bits - 1)) - 1,
            _ => (1 << bits) - 1,
        }
    }
}

/// The type of an integer constant (ISO C17 6.4.4.1p5): the first type of the list for its suffix and
/// radix that can hold the value. `None` if there is none, e.g. `9223372036854775808` without a suffix.
pub fn int_literal_type(lit: &IntLit, model: DataModel) -> Option<IntType> {
    let list = match lit.longs {
        0 => &IntType::ALL[6..],
        1 => &IntType::ALL[8..],
        _ => &IntType::ALL[10..],
    };
    list.iter().copied().find(|t| {
        let allowed = if lit.unsigned {
            !t.is_signed()
        } else {
            // only octal and hexadecimal constants become unsigned without a suffix
            t.is_signed() || lit.radix != IntRadix::Decimal
        };
        allowed && i128::from(lit.value) <= t.max_value(model)
    })
}

/// Index of a [`Type`] in its [`TypeTable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId(u32);

/// A type with its qualifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QualType {
    /// The unqualified type.
    pub ty: TypeId,
    /// `const` applies.
    pub is_const: bool,
}

impl QualType {
    /// `ty` without qualifiers.
    pub fn unqualified(ty: TypeId) -> QualType {
        QualType {
            ty,
            is_const: false,
        }
    }
}

/// An unqualified type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    /// `void`
    Void,
    /// An integer type.
    Int(IntType),
    /// A function type.
    Function(FunctionType),
}

/// Return and parameter types of a function. Top-level qualifiers are not part of a function type
/// (ISO C17 6.7.6.3p5 and p15), so both are unqualified.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FunctionType {
    /// Return type.
    pub ret: TypeId,
    /// Parameter types; empty for `(void)` and for `()`, which mean the same in yekc (DECL-09).
    pub params: Vec<TypeId>,
    /// The list ends in `, ...`.
    pub variadic: bool,
}

/// Interned types: each distinct type is stored once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypeTable {
    types: Vec<Type>,
    ids: HashMap<Type, TypeId>,
}

impl TypeTable {
    /// An empty table.
    pub fn new() -> TypeTable {
        TypeTable::default()
    }

    /// The id of `ty`, adding it if it is new.
    pub fn intern(&mut self, ty: Type) -> TypeId {
        if let Some(&id) = self.ids.get(&ty) {
            return id;
        }
        let id = TypeId(u32::try_from(self.types.len()).expect("too many types"));
        self.types.push(ty.clone());
        self.ids.insert(ty, id);
        id
    }

    /// The type with this id. Panics if the id belongs to another table.
    pub fn get(&self, id: TypeId) -> &Type {
        &self.types[id.0 as usize]
    }

    /// Size in bytes, or `None` for `void` and function types, which have none.
    pub fn size_of(&self, id: TypeId, model: DataModel) -> Option<u64> {
        match self.get(id) {
            Type::Int(i) => Some(i.size(model).into()),
            Type::Void | Type::Function(_) => None,
        }
    }

    /// The C spelling, e.g. `const unsigned int` or `int (char, ...)`.
    pub fn display(&self, q: QualType) -> String {
        let name = self.display_type(q.ty);
        if q.is_const {
            format!("const {name}")
        } else {
            name
        }
    }

    /// The C spelling of an unqualified type.
    pub fn display_type(&self, id: TypeId) -> String {
        match self.get(id) {
            Type::Void => "void".to_owned(),
            Type::Int(i) => i.as_str().to_owned(),
            Type::Function(f) => {
                let mut params: Vec<String> =
                    f.params.iter().map(|p| self.display_type(*p)).collect();
                if f.variadic {
                    params.push("...".to_owned());
                }
                if params.is_empty() {
                    params.push("void".to_owned());
                }
                format!("{} ({})", self.display_type(f.ret), params.join(", "))
            }
        }
    }
}

/// The type named by declaration specifiers (ISO C17 6.7.2p2: a multiset, so order does not matter).
///
/// An invalid combination is `E0305`. `Ok(None)` stands for `struct`, `enum` and typedef names, which
/// the parser does not accept before Sprint 00-29.
pub(crate) fn specs_type(specs: &DeclSpecs) -> Result<Option<Type>, Box<Diagnostic>> {
    let (mut void, mut boolean, mut char, mut short, mut int) = (0, 0, 0, 0, 0);
    let (mut long, mut signed, mut unsigned) = (0, 0, 0);
    for t in &specs.types {
        *match &t.node {
            TypeSpecifier::Void => &mut void,
            TypeSpecifier::Bool => &mut boolean,
            TypeSpecifier::Char => &mut char,
            TypeSpecifier::Short => &mut short,
            TypeSpecifier::Int => &mut int,
            TypeSpecifier::Long => &mut long,
            TypeSpecifier::Signed => &mut signed,
            TypeSpecifier::Unsigned => &mut unsigned,
            TypeSpecifier::Struct(_) | TypeSpecifier::Enum(_) | TypeSpecifier::TypedefName(_) => {
                return Ok(None)
            }
        } += 1;
    }
    let pick = |s: IntType, u: IntType| Type::Int(if unsigned == 1 { u } else { s });
    let ty = match (void, boolean, char, short, int, long, signed + unsigned) {
        (1, 0, 0, 0, 0, 0, 0) => Type::Void,
        (0, 1, 0, 0, 0, 0, 0) => Type::Int(IntType::Bool),
        (0, 0, 1, 0, 0, 0, 0) => Type::Int(IntType::Char),
        (0, 0, 1, 0, 0, 0, 1) => pick(IntType::SChar, IntType::UChar),
        (0, 0, 0, 1, 0 | 1, 0, 0 | 1) => pick(IntType::Short, IntType::UShort),
        (0, 0, 0, 0, 1, 0, 0) | (0, 0, 0, 0, 0 | 1, 0, 1) => pick(IntType::Int, IntType::UInt),
        (0, 0, 0, 0, 0 | 1, 1, 0 | 1) => pick(IntType::Long, IntType::ULong),
        (0, 0, 0, 0, 0 | 1, 2, 0 | 1) => pick(IntType::LongLong, IntType::ULongLong),
        _ => return Err(Box::new(invalid_specifiers(specs))),
    };
    Ok(Some(ty))
}

/// `E0305`: the specifiers do not name a type.
fn invalid_specifiers(specs: &DeclSpecs) -> Diagnostic {
    let words: Vec<&str> = specs
        .types
        .iter()
        .map(|t| match &t.node {
            TypeSpecifier::Void => "void",
            TypeSpecifier::Bool => "_Bool",
            TypeSpecifier::Char => "char",
            TypeSpecifier::Short => "short",
            TypeSpecifier::Int => "int",
            TypeSpecifier::Long => "long",
            TypeSpecifier::Signed => "signed",
            TypeSpecifier::Unsigned => "unsigned",
            TypeSpecifier::Struct(_) => "struct",
            TypeSpecifier::Enum(_) => "enum",
            TypeSpecifier::TypedefName(name) => &name.name,
        })
        .collect();
    Diagnostic::error(
        format!(
            "invalid combination of type specifiers `{}`",
            words.join(" ")
        ),
        specs.span,
    )
    .with_code("E0305")
    .with_label("does not name a type")
}

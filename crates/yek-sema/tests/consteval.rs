//! Integer constant expressions (Sprint 00-15, EXPR-14).

use yek_ast::{Expr, ExternalDecl, InitializerKind};
use yek_sema::{analyze, ConstErrorKind, DataModel};

use ConstErrorKind::{DivisionByZero, NotConstant, Overflow, ShiftCount};
use DataModel::{Llp64, Lp64};

fn initializer(unit: &yek_ast::TranslationUnit) -> &Expr {
    let Some(ExternalDecl::Declaration(d)) = unit.items.last() else {
        panic!("no declaration")
    };
    let Some(InitializerKind::Expr(e)) = d.declarators[0].init.as_ref().map(|i| &i.kind) else {
        panic!("no initializer")
    };
    e
}

/// The value of `expr`, or the error and the text it points at.
fn eval(expr: &str, model: DataModel) -> Result<i128, (ConstErrorKind, String)> {
    let src = format!("int a; int f(void); int x = {expr};");
    let r = yek_parser::parse_translation_unit(&src);
    assert!(r.diagnostics.is_empty(), "{expr}: {:?}", r.diagnostics);
    let unit = r.value.unwrap();
    analyze(&unit, model)
        .eval_constant(initializer(&unit))
        .map_err(|e| (e.kind, e.span.slice(&src).unwrap().to_owned()))
}

#[test]
fn values() {
    for (expr, want) in [
        ("42", 42),
        ("0x10 + 010", 24),
        ("'A'", 65),
        ("'\\xff'", -1), // `char` is signed
        ("-5", -5),
        ("+5", 5),
        ("~0", -1),
        ("!0 + !7", 1),
        ("2 + 3 * 4 - 1", 13),
        ("10 - 3 - 2", 5),
        // division truncates toward zero
        ("-7 / 2", -3),
        ("-7 % 2", -1),
        ("7 % -2", 1),
        ("1 << 30", 1 << 30),
        ("-8 >> 1", -4), // arithmetic shift
        ("0xF0 & 0x3C", 0x30),
        ("0xF0 | 0x0F", 0xFF),
        ("0xF0 ^ 0xFF", 0x0F),
        ("3 < 4", 1),
        ("3 >= 4", 0),
        ("3 == 3 != 0", 1),
        ("2 && 3", 1),
        ("0 || 0", 0),
        ("1 ? 10 : 20", 10),
        ("0 ? 10 : 20", 20),
        ("(1 + 2) * 3", 9),
        // unsigned arithmetic wraps
        ("0u - 1", 0xFFFF_FFFF),
        ("-1u", 0xFFFF_FFFF),
        ("~0u", 0xFFFF_FFFF),
        ("4294967295u + 1", 0),
        ("4294967295u * 4294967295u", 1),
        ("0xFFFFFFFFFFFFFFFFu * 0xFFFFFFFFFFFFFFFFu", 1),
        ("0x80000000u << 1", 0),
        // a negative operand becomes unsigned
        ("-1 < 0u", 0),
        ("-1 > 0u", 1),
        ("-1 / 2u", 0x7FFF_FFFF),
        ("1 ? -1 : 0u", 0xFFFF_FFFF),
        // but not if the common type is a wider signed one
        ("-1 < 0", 1),
        ("-1ll < 0u", 1),
        // casts
        ("(char)200", -56),
        ("(unsigned char)-1", 255),
        ("(unsigned char)256", 0),
        ("(short)65535", -1),
        ("(_Bool)256", 1),
        ("(_Bool)0", 0),
        ("(int)4294967295u", -1),
        ("(long long)-1", -1),
        ("(unsigned long long)-1", u64::MAX.into()),
        // limits
        ("2147483647", i32::MAX.into()),
        ("-2147483647 - 1", i32::MIN.into()),
        ("9223372036854775807", i64::MAX.into()),
        ("2147483648 + 2147483648", 1 << 32),
        // sizeof does not evaluate its operand
        ("sizeof(char)", 1),
        ("sizeof(long long) * 2", 16),
        ("sizeof a", 4),
        ("sizeof(a = 1)", 4),
        ("sizeof f()", 4),
        ("sizeof(char) - 2 > 0", 1),
        ("sizeof 'a'", 4),
        ("sizeof(1 / 0)", 4),
        // operands that are not evaluated may be undefined
        ("0 && 1 / 0", 0),
        ("1 || 1 / 0", 1),
        ("1 ? 2 : 1 / 0", 2),
        ("0 ? 1 / 0 : 2", 2),
    ] {
        assert_eq!(eval(expr, Lp64), Ok(want), "{expr}");
        assert_eq!(eval(expr, Llp64), Ok(want), "{expr}");
    }
}

#[test]
fn values_that_depend_on_the_data_model() {
    for (expr, lp64, llp64) in [
        ("sizeof(long)", Ok(8), Ok(4)),
        ("-1l < 0u", Ok(1), Ok(0)),
        (
            "1l << 40",
            Ok(1 << 40),
            Err((ShiftCount, "1l << 40".to_owned())),
        ),
        ("(long)4294967295u", Ok(4_294_967_295), Ok(-1)),
    ] {
        assert_eq!(eval(expr, Lp64), lp64, "{expr}");
        assert_eq!(eval(expr, Llp64), llp64, "{expr}");
    }
}

#[test]
fn undefined_operations_are_errors() {
    for (expr, kind, at) in [
        ("1 / 0", DivisionByZero, "1 / 0"),
        ("1 % 0", DivisionByZero, "1 % 0"),
        ("1u / 0", DivisionByZero, "1u / 0"),
        ("2 + (3 / 0)", DivisionByZero, "3 / 0"),
        ("1 && 1 / 0", DivisionByZero, "1 / 0"),
        ("2147483647 + 1", Overflow, "2147483647 + 1"),
        ("-2147483647 - 2", Overflow, "-2147483647 - 2"),
        ("65536 * 65536", Overflow, "65536 * 65536"),
        ("-(-2147483647 - 1)", Overflow, "-(-2147483647 - 1)"),
        ("(-2147483647 - 1) / -1", Overflow, "(-2147483647 - 1) / -1"),
        ("(-2147483647 - 1) % -1", Overflow, "(-2147483647 - 1) % -1"),
        (
            "9223372036854775807 + 1",
            Overflow,
            "9223372036854775807 + 1",
        ),
        ("1 << 31", Overflow, "1 << 31"),
        ("-1 << 1", Overflow, "-1 << 1"),
        ("1 << 32", ShiftCount, "1 << 32"),
        ("1 >> -1", ShiftCount, "1 >> -1"),
        ("1u << 32", ShiftCount, "1u << 32"),
        ("(char)1 << 32", ShiftCount, "(char)1 << 32"),
    ] {
        assert_eq!(eval(expr, Lp64), Err((kind, at.to_owned())), "{expr}");
    }
}

#[test]
fn what_is_not_constant() {
    for (expr, at) in [
        ("a", "a"),
        ("1 + a * 2", "a"),
        ("f()", "f()"),
        ("a = 1", "a = 1"),
        ("a++", "a++"),
        ("-(1, 2)", "1, 2"),
        // also where it would not be evaluated
        ("0 && a", "a"),
        ("1 ? 1 : a", "a"),
        ("1 / 0 + a", "a"),
    ] {
        assert_eq!(
            eval(expr, Lp64),
            Err((NotConstant, at.to_owned())),
            "{expr}"
        );
    }
    // an expression with a type error has no value; nothing panics
    assert!(eval("f + 1", Lp64).is_err());
    assert!(eval("sizeof(void)", Lp64).is_err());
    assert!(eval("nope", Lp64).is_err());
}

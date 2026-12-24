//! Type checking tests (Sprint 00-15): types of expressions, conversions, lvalues, calls and the errors
//! E0311..E0320. Constant evaluation is tested in `consteval.rs`.

use yek_ast::{Expr, ExternalDecl, InitializerKind};
use yek_diagnostics::{render, RenderOptions, SourceFile};
use yek_sema::{analyze, Analysis, DataModel, IntType};

use DataModel::{Llp64, Lp64};

fn check_for(src: &str, model: DataModel) -> (yek_ast::TranslationUnit, Analysis) {
    let r = yek_parser::parse_translation_unit(src);
    assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    let unit = r.value.unwrap();
    let a = analyze(&unit, model);
    (unit, a)
}

/// `(code, text under the primary span)` of every error.
fn errors(src: &str) -> Vec<(&'static str, &str)> {
    let (_, a) = check_for(src, Lp64);
    a.diagnostics
        .iter()
        .map(|d| (d.code.unwrap(), d.span.slice(src).unwrap()))
        .collect()
}

fn ok(src: &str) {
    assert_eq!(errors(src), [], "{src}");
}

const NAMES: &str =
    "_Bool b; char c; unsigned char uc; short s; unsigned short us; int i; unsigned u;\n\
     long l; unsigned long ul; long long ll; unsigned long long ull; const int k;\n\
     void v(void); int f(int, char); unsigned char g(); int p(int, ...);\n";

/// Errors of `expr` used as a statement where the names above are declared.
fn expr_errors(expr: &str) -> Vec<(&'static str, String)> {
    let src = format!("{NAMES}void test(void) {{ {expr}; }}");
    errors(&src)
        .into_iter()
        .map(|(c, t)| (c, t.to_owned()))
        .collect()
}

/// The type of `expr` where the names above are declared.
fn type_in(expr: &str, model: DataModel) -> String {
    let src = format!("{NAMES}void test(void) {{ {expr}; }}");
    let (_, a) = check_for(&src, model);
    assert!(a.is_ok(), "{expr}: {:?}", a.diagnostics);
    let start = src.rfind(&format!("{expr}; }}")).unwrap() as u32;
    let span = yek_diagnostics::Span::new(start, start + expr.len() as u32);
    a.types.display_type(a.expr_type(span).unwrap())
}

// ---- types of expressions -----------------------------------------------------------------------

#[test]
fn types_of_expressions() {
    for (expr, want) in [
        // operands
        ("c", "char"),
        ("k", "int"), // the qualifier is not part of a value's type
        ("(us)", "unsigned short"),
        ("1", "int"),
        ("1u", "unsigned int"),
        ("1ll", "long long"),
        ("'a'", "int"),
        ("v", "void (void)"),
        // unary: promotion
        ("+c", "int"),
        ("-us", "int"),
        ("~b", "int"),
        ("-u", "unsigned int"),
        ("~ll", "long long"),
        ("!ull", "int"),
        // `++` and `--` keep the type of the object
        ("++c", "char"),
        ("us--", "unsigned short"),
        // binary
        ("c + c", "int"),
        ("i * u", "unsigned int"),
        ("i / l", "long"),
        ("c % ull", "unsigned long long"),
        ("us & uc", "int"),
        ("ull < i", "int"),
        ("ul == l", "int"),
        ("ull && ull", "int"),
        // the type of a shift is that of the promoted left operand
        ("c << ull", "int"),
        ("ull >> c", "unsigned long long"),
        ("1 + 2 + 3l", "long"),
        ("1l + 2 < 3", "int"),
        // assignment has the type of the left side
        ("c = ull", "char"),
        ("us += ll", "unsigned short"),
        ("i = c = l", "int"),
        // conditional, comma
        ("i ? c : c", "int"),
        ("i ? 1 : 2u", "unsigned int"),
        ("i ? v() : v()", "void"),
        ("i, c", "char"),
        // casts, sizeof
        ("(char)ull", "char"),
        ("(const short)i", "short"),
        ("(void)i", "void"),
        ("(void)v()", "void"),
        // calls
        ("v()", "void"),
        ("f(1, 2)", "int"),
        ("(f)(ull, b)", "int"),
        ("g()", "unsigned char"),
        ("p(1)", "int"),
        ("p(1, c, ull)", "int"),
    ] {
        assert_eq!(type_in(expr, Lp64), want, "{expr}");
        assert_eq!(type_in(expr, Llp64), want, "{expr}");
    }
}

#[test]
fn types_that_depend_on_the_data_model() {
    for (expr, lp64, llp64) in [
        // `long` holds every `unsigned int` only where it has 64 bits
        ("l + u", "long", "unsigned long"),
        ("l + ull", "unsigned long long", "unsigned long long"),
        ("ll + ul", "unsigned long long", "long long"),
        ("sizeof i", "unsigned long", "unsigned long long"),
        ("sizeof(int)", "unsigned long", "unsigned long long"),
        ("2147483648", "long", "long long"),
    ] {
        assert_eq!(type_in(expr, Lp64), lp64, "{expr}");
        assert_eq!(type_in(expr, Llp64), llp64, "{expr}");
    }
}

/// The usual arithmetic conversions, checked by their properties for every pair of types.
#[test]
fn common_type_properties() {
    for model in [Lp64, Llp64] {
        for a in IntType::ALL {
            let promoted = a.promoted();
            assert!(promoted.size(model) >= 4);
            assert!(promoted.min_value(model) <= a.min_value(model));
            assert!(promoted.max_value(model) >= a.max_value(model));
            assert_eq!(a.common(a, model), promoted);
            for b in IntType::ALL {
                let common = a.common(b, model);
                assert_eq!(common, b.common(a, model), "{a:?} {b:?}");
                assert_eq!(common, a.promoted().common(b.promoted(), model));
                // it holds every value of both operands, unless a negative value meets an unsigned type
                let max = a.max_value(model).max(b.max_value(model));
                assert!(common.max_value(model) >= max, "{a:?} {b:?}");
                if common.is_signed() {
                    let min = a.min_value(model).min(b.min_value(model));
                    assert!(common.min_value(model) <= min, "{a:?} {b:?}");
                } else {
                    // never unsigned without need: some promoted operand is unsigned
                    assert!(!a.promoted().is_signed() || !b.promoted().is_signed());
                }
            }
        }
    }
}

/// Every expression of an accepted program has a type.
#[test]
fn every_expression_is_typed() {
    struct All<'a>(&'a Analysis, usize);
    impl yek_ast::Visitor for All<'_> {
        fn visit_expr(&mut self, e: &Expr) {
            assert!(self.0.expr_type(e.span).is_some(), "{e:?}");
            self.1 += 1;
            yek_ast::visit::walk_expr(self, e);
        }
    }
    let src =
        "int g = 1 + 2 * 3; int f(int a, char b) { int x = a, y; y = x; if (a) x++; else --x;\n\
               while (a < 3) a += (b, 1); do ; while (!a); for (int i = 0; i < 3; ++i) f(i, 'c');\n\
               for (y = 0; ; y--) { (void)y; break; } return sizeof(int) + sizeof x ? -a : ~b; }";
    let (unit, a) = check_for(src, Lp64);
    assert!(a.is_ok(), "{:?}", a.diagnostics);
    let mut all = All(&a, 0);
    yek_ast::Visitor::visit_unit(&mut all, &unit);
    assert!(all.1 > 50, "{}", all.1);
}

// ---- errors -------------------------------------------------------------------------------------

#[test]
fn only_objects_can_be_modified() {
    for (expr, at) in [
        ("1 = 2", "1"),
        ("(i++) = 2", "(i++)"),
        ("f(1, 2) = 3", "f(1, 2)"),
        ("-i += 1", "-i"),
        ("sizeof i = 1", "sizeof i"),
        ("++1", "1"),
        ("i++ ++", "i++"),
        ("--(i + 1)", "(i + 1)"),
        ("(i = 1)++", "(i = 1)"),
        ("f = 1", "f"),
        ("(f)++", "(f)"),
    ] {
        assert_eq!(expr_errors(expr), [("E0311", at.to_owned())], "{expr}");
    }
    let msg = |e: &str| {
        let src = format!("{NAMES}void test(void) {{ {e}; }}");
        check_for(&src, Lp64).1.diagnostics[0].message.clone()
    };
    assert_eq!(msg("1 = 2"), "cannot assign to this expression");
    assert_eq!(msg("++1"), "cannot increment this expression");
    assert_eq!(msg("1--"), "cannot decrement this expression");
}

#[test]
fn void_has_no_value() {
    for expr in [
        "v() + 1",
        "1 + v()",
        "-v()",
        "!v()",
        "i = v()",
        "i += v()",
        "f(1, v())",
        "v() ? 1 : 2",
        "i ? v() : 1",
        "i ? 1 : v()",
        "(int)v()",
        "v() && 1",
        "i << v()",
    ] {
        assert_eq!(expr_errors(expr), [("E0313", "v()".to_owned())], "{expr}");
    }
    for stmt in [
        "if (v()) ;",
        "while (v()) ;",
        "do ; while (v());",
        "for (; v(); ) ;",
        "int x = v();",
    ] {
        assert_eq!(expr_errors(stmt), [("E0313", "v()".to_owned())], "{stmt}");
    }
    // ignoring it is fine
    for stmt in ["v()", "(v())", "v(), 1", "for (v(); ; v()) ;", "(void)v()"] {
        assert_eq!(expr_errors(stmt), [], "{stmt}");
    }
}

#[test]
fn functions_are_not_values() {
    for expr in [
        "f + 1",
        "!f",
        "i = f",
        "f == f",
        "p(1, f)",
        "f ? 1 : 2",
        "(int)f",
        "i ? f : 1",
    ] {
        let got = expr_errors(expr);
        assert!(!got.is_empty(), "{expr}");
        assert!(
            got.iter().all(|e| *e == ("E0314", "f".to_owned())),
            "{expr}: {got:?}"
        );
    }
    assert_eq!(expr_errors("f"), []);
    assert_eq!(expr_errors("(void)f"), []);
}

#[test]
fn only_functions_are_called() {
    assert_eq!(expr_errors("i()"), [("E0315", "i".to_owned())]);
    assert_eq!(expr_errors("f(1, 2)(3)"), [("E0315", "f(1, 2)".to_owned())]);
    assert_eq!(expr_errors("1(2)"), [("E0315", "1".to_owned())]);
    assert_eq!(expr_errors("v()()"), [("E0315", "v()".to_owned())]);
}

#[test]
fn argument_counts() {
    for (expr, at, want) in [
        (
            "f(1)",
            "f",
            "wrong number of arguments to `f`: expected 2, found 1",
        ),
        (
            "f()",
            "f",
            "wrong number of arguments to `f`: expected 2, found 0",
        ),
        (
            "f(1, 2, 3, 4)",
            "3",
            "wrong number of arguments to `f`: expected 2, found 4",
        ),
        (
            "v(1)",
            "1",
            "wrong number of arguments to `v`: expected 0, found 1",
        ),
        (
            "g(1)",
            "1",
            "wrong number of arguments to `g`: expected 0, found 1",
        ),
        (
            "p()",
            "p",
            "wrong number of arguments to `p`: expected at least 1, found 0",
        ),
    ] {
        assert_eq!(expr_errors(expr), [("E0316", at.to_owned())], "{expr}");
        let src = format!("{NAMES}void test(void) {{ {expr}; }}");
        let (_, a) = check_for(&src, Lp64);
        assert_eq!(a.diagnostics[0].message, want);
        assert_eq!(a.diagnostics[0].secondary.len(), 1);
    }
}

#[test]
fn sizeof_needs_a_size() {
    for (expr, at) in [
        ("sizeof(void)", "void"),
        ("sizeof v()", "v()"),
        ("sizeof f", "f"),
        ("sizeof(f)", "(f)"),
    ] {
        assert_eq!(expr_errors(expr), [("E0317", at.to_owned())], "{expr}");
    }
}

#[test]
fn literals_without_a_type() {
    let big = "9223372036854775808";
    assert_eq!(expr_errors(big), [("E0312", big.to_owned())]);
    assert_eq!(expr_errors("9223372036854775808u"), []);
    assert_eq!(expr_errors("0x8000000000000000"), []);
    assert_eq!(expr_errors("p(1, \"a\")"), [("E0320", "\"a\"".to_owned())]);
}

#[test]
fn type_names_are_checked() {
    let want = [("E0305", "short char".to_owned())];
    assert_eq!(expr_errors("(short char)i"), want);
    assert_eq!(expr_errors("sizeof(short char)"), want);
}

#[test]
fn one_mistake_gives_one_error() {
    // the expressions around an error are not reported
    for expr in [
        "i = 1 + -(v() * 2) + f(1, 2)",
        "f(v() + 1, 2) + 1",
        "sizeof(v() + 1) + 1",
        "(char)(v() + 1) ? 1 : 2",
    ] {
        assert_eq!(expr_errors(expr), [("E0313", "v()".to_owned())], "{expr}");
    }
    // undeclared names, invalid declarations
    assert_eq!(expr_errors("i = nope + 1"), [("E0304", "nope".to_owned())]);
    assert_eq!(expr_errors("nope = 1"), [("E0304", "nope".to_owned())]);
    assert_eq!(
        expr_errors("nope(1)++"),
        [
            ("E0304", "nope".to_owned()),
            ("E0311", "nope(1)".to_owned())
        ]
    );
    assert_eq!(
        errors("void x; int f(void) { return x + 1; }"),
        [("E0306", "x")]
    );
    assert_eq!(errors("int f(void) = 1 + 2;"), [("E0307", "1 + 2")]);
    // but independent errors are all found
    assert_eq!(
        expr_errors("v() + f(1), k = 1, 2 = 3"),
        [
            ("E0313", "v()".to_owned()),
            ("E0316", "f".to_owned()),
            ("E0310", "k".to_owned()),
            ("E0311", "2".to_owned()),
        ]
    );
}

#[test]
fn checks_reach_every_place_with_an_expression() {
    for body in [
        "1 = 2;",
        "{ 1 = 2; }",
        "int x = 1 = 2;",
        "if (1 = 2) ;",
        "if (1) 1 = 2;",
        "if (1) ; else 1 = 2;",
        "while (1) 1 = 2;",
        "do 1 = 2; while (1);",
        "for (1 = 2; ; ) ;",
        "for (int x = 1 = 2; ; ) ;",
        "for (; 1 = 2; ) ;",
        "for (; ; 1 = 2) ;",
        "for (; ; ) 1 = 2;",
        "return 1 = 2;",
        "sizeof(1 = 2);",
    ] {
        assert_eq!(
            errors(&format!("int f(void) {{ {body} }}")),
            [("E0311", "1")],
            "{body}"
        );
    }
    assert_eq!(errors("int g = 1 = 2;"), [("E0311", "1")]);
}

#[test]
fn file_scope_initializers_are_constant() {
    ok("int a = 1 + 2 * 3; char b = 'x'; unsigned long c = sizeof(int) + sizeof a; int d = -(int)5u;");
    for (src, at) in [
        ("int a; int b = a;", "a"),
        ("const int a = 1; int b = a + 1;", "a"),
        ("int f(void); int b = 1 + f();", "f()"),
        ("int a; int b = (1, 2);", "1, 2"),
        ("int a; int b = 1 || a++;", "a++"),
    ] {
        assert_eq!(errors(src), [("E0318", at)], "{src}");
    }
    for (src, at) in [
        ("int a = 1 / 0;", "1 / 0"),
        ("int a = 2147483647 + 1;", "2147483647 + 1"),
        ("int a = 1 << 32;", "1 << 32"),
    ] {
        assert_eq!(errors(src), [("E0319", at)], "{src}");
    }
    // locals may be initialized with anything, and undefined behaviour is not diagnosed there
    ok("int f(int a) { int b = a, c = 1 / 0; return b + c; }");
}

#[test]
fn rendered_diagnostics_are_pinned() {
    let show = |src: &str| {
        let (_, a) = check_for(src, Lp64);
        let file = SourceFile::new("main.c", src);
        render(&a.diagnostics[0], &file, &RenderOptions::default())
    };
    assert_eq!(
        show("int f(int a);\nint g(void) { return f(1, 2); }\n"),
        "error[E0316]: wrong number of arguments to `f`: expected 1, found 2\n \
         --> main.c:2:27\n  \
         |\n\
         1 | int f(int a);\n  \
         |     - declared here\n\
         2 | int g(void) { return f(1, 2); }\n  \
         |                           ^ expected 1 argument\n\n"
    );
    assert_eq!(
        show("int x = 1;\nint y = x;\n"),
        "error[E0318]: initializer of a file-scope variable is not a constant expression\n \
         --> main.c:2:9\n  \
         |\n\
         2 | int y = x;\n  \
         |         ^ not constant\n\n"
    );
}

#[test]
fn long_operator_chains_do_not_nest() {
    let chain = " + 1".repeat(2_000);
    let (unit, a) = check_for(
        &format!("int x = 1{chain}; int f(int a) {{ return a{chain}; }}"),
        Lp64,
    );
    assert!(a.is_ok());
    let ExternalDecl::Declaration(d) = &unit.items[0] else {
        panic!()
    };
    let InitializerKind::Expr(e) = &d.declarators[0].init.as_ref().unwrap().kind else {
        panic!()
    };
    assert_eq!(a.eval_constant(e), Ok(2_001));
}

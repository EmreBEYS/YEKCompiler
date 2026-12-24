//! Function semantics tests (Sprint 00-16): `return`, `break`/`continue`, parameter names and `main`
//! (E0321..E0325).

use yek_diagnostics::{render, RenderOptions, SourceFile};
use yek_sema::{analyze, Analysis, DataModel};

fn check(src: &str) -> Analysis {
    let r = yek_parser::parse_translation_unit(src);
    assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    analyze(&r.value.unwrap(), DataModel::Lp64)
}

/// `(code, text under the primary span)` of every error.
fn errors(src: &str) -> Vec<(&'static str, &str)> {
    check(src)
        .diagnostics
        .iter()
        .map(|d| (d.code.unwrap(), d.span.slice(src).unwrap()))
        .collect()
}

fn ok(src: &str) {
    assert_eq!(errors(src), [], "{src}");
}

// ---- return -------------------------------------------------------------------------------------

#[test]
fn return_matches_the_function() {
    for ty in [
        "_Bool",
        "char",
        "unsigned short",
        "int",
        "unsigned long long",
        "const int",
    ] {
        ok(&format!("{ty} f(void) {{ return 1; }}"));
        let src = format!("{ty} f(void) {{ return; }}");
        assert_eq!(errors(&src), [("E0322", "return;")], "{src}");
    }
    ok("void f(void) { return; }");
    ok("void f(int a) { if (a) return; while (a) { return; } }");
    assert_eq!(errors("void f(void) { return 1; }"), [("E0321", "1")]);
    // not even a `void` expression
    assert_eq!(
        errors("void g(void); void f(void) { return g(); }"),
        [("E0321", "g()")]
    );
}

#[test]
fn a_returned_value_must_be_a_value() {
    assert_eq!(
        errors("void g(void); int f(void) { return g(); }"),
        [("E0313", "g()")]
    );
    assert_eq!(errors("int f(void) { return f; }"), [("E0314", "f")]);
}

#[test]
fn every_return_is_checked() {
    assert_eq!(
        errors("int f(int a) { if (a) return; else return; for (;;) { return; } return a; }"),
        [("E0322", "return;"); 3]
    );
    // each function has its own return type
    assert_eq!(
        errors("void f(void) { return 1; } int g(void) { return 2; } void h(void) { return 3; }"),
        [("E0321", "1"), ("E0321", "3")]
    );
}

#[test]
fn the_end_of_a_function_may_be_reached() {
    ok("int f(int a) { if (a) return 1; }");
    ok("int f(void) { }");
    ok("int main(void) { }");
}

#[test]
fn return_causes_no_follow_up_errors() {
    // an error in the value, in the return type, or in another declaration of the function
    for (src, code) in [
        ("void f(void) { return nope; }", "E0304"),
        ("short char f(void) { return 1; }", "E0305"),
        ("short char f(void) { return; }", "E0305"),
        ("void f(void); int f(void) { return 1; }", "E0309"),
        ("int f(void); void f(void) { return; }", "E0309"),
        (
            "int f(void) { return 1; } void f(void) { return; }",
            "E0301",
        ),
    ] {
        let got: Vec<_> = errors(src).into_iter().map(|(c, _)| c).collect();
        assert_eq!(got, [code], "{src}");
    }
}

// ---- break and continue -------------------------------------------------------------------------

#[test]
fn jumps_inside_loops() {
    for jump in ["break;", "continue;"] {
        for body in [
            format!("while (1) {jump}"),
            format!("do {jump} while (1);"),
            format!("for (;;) {jump}"),
            format!("for (int i = 0; ; ) {{ {{ if (i) {jump} else {{ {jump} }} }} }}"),
            // after an inner loop the outer one is still open
            format!("while (1) {{ while (1) ; {jump} }}"),
        ] {
            ok(&format!("void f(void) {{ {body} }}"));
        }
    }
}

#[test]
fn jumps_outside_loops() {
    for jump in ["break;", "continue;"] {
        for body in [
            jump.to_owned(),
            format!("{{ {jump} }}"),
            format!("if (1) {jump}"),
            format!("if (1) ; else {jump}"),
            format!("while (1) ; {jump}"),
            format!("do ; while (1); {jump}"),
            format!("for (;;) {{ }} {jump}"),
        ] {
            let src = format!("void f(void) {{ {body} }}");
            assert_eq!(errors(&src), [("E0323", jump)], "{src}");
        }
    }
    // a loop in one function does not reach into the next
    assert_eq!(
        errors("void f(void) { while (1) break; } void g(void) { break; }"),
        [("E0323", "break;")]
    );
}

// ---- parameters ---------------------------------------------------------------------------------

#[test]
fn definitions_name_their_parameters() {
    ok("int f(int, char); int f(int a, char b) { return a + b; }");
    ok("int f(void) { return 0; } int g() { return 0; }");
    assert_eq!(errors("void f(int) { }"), [("E0324", "int")]);
    assert_eq!(
        errors("void f(int a, const char, long, ...) { }"),
        [("E0324", "const char"), ("E0324", "long")]
    );
    // a `void` parameter is a different mistake
    assert_eq!(errors("void f(const void) { }"), [("E0306", "const void")]);
}

// ---- main ---------------------------------------------------------------------------------------

#[test]
fn main_has_a_fixed_type() {
    for src in [
        "int main(void) { return 0; }",
        "int main() { return 0; }",
        "int main(void); int main(void) { }",
        "const int main(void) { return 0; }",
        // only the function at file scope is the program's entry point
        "int f(void) { int main = 1; return main; }",
        "int main;",
        "",
    ] {
        ok(src);
    }
    for (src, ty) in [
        ("void main(void) { }", "void (void)"),
        ("long main(void);", "long (void)"),
        ("unsigned main(void) { return 0; }", "unsigned int (void)"),
        ("int main(int argc) { return argc; }", "int (int)"),
        ("int main(int a, ...);", "int (int, ...)"),
    ] {
        assert_eq!(errors(src), [("E0325", "main")], "{src}");
        let d = &check(src).diagnostics[0];
        let label = format!("declared here as `{ty}`");
        assert_eq!(d.label.as_deref(), Some(label.as_str()));
        assert_eq!(
            d.notes.len(),
            usize::from(ty.contains("int)") || ty.contains("..."))
        );
    }
    // reported once, at the first declaration
    assert_eq!(
        errors("void main(void); void main(void) { }"),
        [("E0325", "main")]
    );
}

#[test]
fn rendered_diagnostics_are_pinned() {
    let show = |src: &str| {
        let a = check(src);
        let file = SourceFile::new("main.c", src);
        render(&a.diagnostics[0], &file, &RenderOptions::default())
    };
    assert_eq!(
        show("int f(void) {\n    return;\n}\n"),
        "error[E0322]: function `f` must return a value\n \
         --> main.c:2:5\n  \
         |\n\
         1 | int f(void) {\n  \
         |     - returns `int`\n\
         2 |     return;\n  \
         |     ^^^^^^^ expected a value of type `int`\n\n"
    );
    assert_eq!(
        show("void f(void) {\n    return 1;\n}\n"),
        "error[E0321]: void function `f` cannot return a value\n \
         --> main.c:2:12\n  \
         |\n\
         1 | void f(void) {\n  \
         |      - returns `void`\n\
         2 |     return 1;\n  \
         |            ^ only `return;` is allowed\n\n"
    );
}

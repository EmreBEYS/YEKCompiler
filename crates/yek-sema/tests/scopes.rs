//! Scope management tests (Sprint 00-13): block, parameter, prototype and `for` scopes, shadowing,
//! duplicate locals (E0303) and undeclared names (E0304). Inputs are parsed with the real parser.

use yek_diagnostics::{render, RenderOptions, SourceFile, Span};
use yek_sema::{analyze, Analysis, DataModel, ScopeKind, SymbolKind};

fn check(src: &str) -> Analysis {
    let r = yek_parser::parse_translation_unit(src);
    assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    analyze(&r.value.unwrap(), DataModel::Lp64)
}

fn ok(src: &str) -> Analysis {
    let a = check(src);
    assert!(a.is_ok(), "{src:?}: {:?}", a.diagnostics);
    a
}

/// `(code, offset of the primary span)` of every error.
fn errors(src: &str) -> Vec<(&'static str, usize)> {
    let a = check(src);
    a.diagnostics
        .iter()
        .map(|d| (d.code.unwrap(), d.span.start as usize))
        .collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    errors(src).into_iter().map(|(c, _)| c).collect()
}

/// Offset of the `n`th (0-based) occurrence of `needle`.
fn nth(src: &str, needle: &str, n: usize) -> usize {
    src.match_indices(needle).nth(n).unwrap().0
}

/// Offset of the declaration that the `n`th occurrence of the one-letter name `name` refers to.
fn target(a: &Analysis, src: &str, name: &str, n: usize) -> usize {
    let at = nth(src, name, n) as u32;
    let id = a
        .symbol_at(Span::new(at, at + name.len() as u32))
        .unwrap_or_else(|| panic!("{name} #{n} is unresolved in {src:?}"));
    a.symbols.symbol(id).first_declaration().start as usize
}

// ---- the scope tree -----------------------------------------------------------------------------

#[test]
fn scope_tree_is_pinned() {
    let src = "int p(int q);\nint f(int a) {\n  int b = a;\n  { int c; }\n  for (int i = 0; i < b; ++i) { int d; }\n  return p(b);\n}\n";
    let a = ok(src);
    assert_eq!(
        a.symbols.dump(),
        "scope 0 file 0..113\n  \
           function p decl 4..5\n  \
           function f decl 18..19 def 18..19\n  \
           scope 1 prototype 5..12\n    \
             parameter q decl 10..11\n  \
           scope 2 function 19..112\n    \
             parameter a decl 24..25\n    \
             variable b decl 35..36 def 35..36\n    \
             scope 3 block 44..54\n      \
               variable c decl 50..51 def 50..51\n    \
             scope 4 for 57..95\n      \
               variable i decl 66..67 def 66..67\n      \
               scope 5 block 85..95\n        \
                 variable d decl 91..92 def 91..92\n"
    );
}

#[test]
fn a_for_without_a_declaration_opens_no_scope() {
    let a = ok("int f(int i) { for (i = 0; i < 3; ++i) ; for (;;) ; return i; }");
    assert!(a.symbols.scopes().all(|(_, s)| s.kind != ScopeKind::For));
}

#[test]
fn every_scope_is_closed_again() {
    let a = ok("int f(int a) { { { int b; } } for (int i;;) { } return a; }");
    assert_eq!(a.symbols.depth(), 1);
    // also after errors
    let a = check("int f(int a, int a) { { int b; int b; { x; } } }");
    assert_eq!(a.symbols.depth(), 1);
}

// ---- resolution ---------------------------------------------------------------------------------

#[test]
fn inner_declarations_shadow_outer_ones() {
    let src = "int x; int f(void) { x; { int x; x; { int x; x; } x; } return x; }";
    let a = ok(src);
    // occurrences: 0 file decl, 1 use, 2 decl, 3 use, 4 decl, 5 use, 6 use, 7 use
    let (file, mid, inner) = (nth(src, "x", 0), nth(src, "x", 2), nth(src, "x", 4));
    for (n, want) in [(1, file), (3, mid), (5, inner), (6, mid), (7, file)] {
        assert_eq!(target(&a, src, "x", n), want, "occurrence {n}");
    }
}

#[test]
fn a_use_before_the_inner_declaration_means_the_outer_one() {
    let src = "int x; int f(void) { { x; int x; x; } return 0; }";
    let a = ok(src);
    assert_eq!(target(&a, src, "x", 1), nth(src, "x", 0));
    assert_eq!(target(&a, src, "x", 3), nth(src, "x", 2));
}

#[test]
fn a_name_is_visible_in_its_own_initializer() {
    // ISO C17 6.2.1p7: the scope begins just after the declarator
    let src = "int x; int f(void) { int x = x; return x; }";
    let a = ok(src);
    assert_eq!(target(&a, src, "x", 2), nth(src, "x", 1));
    // later declarators of one declaration see the earlier ones, not the reverse
    ok("int f(void) { int a = 1, b = a; return b; }");
    assert_eq!(
        codes("int f(void) { int a = b, b = 1; return a; }"),
        ["E0304"]
    );
}

#[test]
fn parameters_shadow_file_scope_and_are_visible_in_the_body() {
    let src = "int x; int f(int x) { return x; }";
    let a = ok(src);
    assert_eq!(target(&a, src, "x", 2), nth(src, "x", 1));
    let at = nth(src, "x", 1) as u32;
    let id = a.symbol_at(Span::new(at, at + 1)).unwrap();
    assert_eq!(a.symbols.symbol(id).kind, SymbolKind::Parameter);
}

#[test]
fn for_declarations_cover_the_whole_loop_only() {
    let src = "int f(void) { for (int i = 0; i < 3; ++i) { i; } return 0; }";
    let a = ok(src);
    let decl = nth(src, "i = 0", 0);
    for text in ["i < 3", "i) {", "i; }"] {
        let at = src.find(text).unwrap() as u32;
        let id = a.symbol_at(Span::new(at, at + 1)).unwrap();
        assert_eq!(
            a.symbols.symbol(id).first_declaration().start as usize,
            decl
        );
    }
    // the body block is nested in the loop's scope, so it may shadow the loop variable
    ok("int f(void) { for (int i = 0; i < 3; ++i) { int i; } return 0; }");
    // two loops in a row may reuse the name; after the loop it is gone
    ok("int f(void) { for (int i = 0;;) ; for (int i = 0;;) ; }");
    assert_eq!(
        codes("int f(void) { for (int i = 0;;) ; return i; }"),
        ["E0304"]
    );
}

#[test]
fn names_are_resolved_in_every_statement_and_expression() {
    // each `u` is undeclared; each function reports it once, so one function per position
    for body in [
        "u;",
        "(u);",
        "-u;",
        "u++;",
        "u + 1;",
        "1 + u;",
        "a = u;",
        "u = 1;",
        "a += u;",
        "u ? 1 : 2;",
        "a ? u : 2;",
        "a ? 1 : u;",
        "a, u;",
        "f(u);",
        "f(f(u));",
        "if (u) ;",
        "if (a) u;",
        "if (a) ; else u;",
        "while (u) ;",
        "while (a) u;",
        "do u; while (a);",
        "do ; while (u);",
        "for (u; ; ) ;",
        "for (; u; ) ;",
        "for (; ; u) ;",
        "for (; ; ) u;",
        "for (int i = u; ; ) ;",
        "{ { u; } }",
        "int b = u;",
        "return u;",
    ] {
        let src = format!("int f(int a) {{ {body} }}");
        assert_eq!(errors(&src), [("E0304", src.rfind('u').unwrap())], "{src}");
    }
    assert_eq!(codes("int g = u;"), ["E0304"]);
}

// ---- functions ----------------------------------------------------------------------------------

#[test]
fn a_function_must_be_declared_before_it_is_called() {
    let src = "int f(void) { return g(); }\nint g(void) { return f(); }\n";
    let a = check(src);
    assert_eq!(errors(src), [("E0304", nth(src, "g", 0))]);
    let d = &a.diagnostics[0];
    assert_eq!(d.message, "call to undeclared function `g`");
    assert!(d.notes[0].contains("DECL-09"), "{:?}", d.notes);
    ok("int g(void);\nint f(void) { return g(); }\nint g(void) { return f(); }\n");
    ok("int f(void) { return f(); }");
}

#[test]
fn block_scope_prototypes() {
    ok("int f(void) { int g(int); int g(int a); return g(1); }");
    ok("int g(int); int f(void) { int g(int); return g(1); }");
    // the prototype is visible in its block only
    let src = "int f(void) { { int g(void); g(); } return g(); }";
    assert_eq!(errors(src), [("E0304", nth(src, "g", 2))]);
}

#[test]
fn block_scope_prototypes_must_not_clash_with_file_scope_variables() {
    let src = "int g; int f(void) { int g(void); return 0; }";
    assert_eq!(errors(src), [("E0302", nth(src, "g", 1))]);
    // the variable comes later; it is entered anyway, so its uses are not reported too
    let src = "int f(void) { int g(void); return 0; } int g; int g; int h(void) { return g; }";
    assert_eq!(errors(src), [("E0302", nth(src, "g", 1))]);
    // a local variable has no linkage: no clash
    ok("int g(void); int f(void) { int g; return g; }");
    ok("int f(void) { int g(void); return g(); } int h(void) { int g; return g; }");
}

#[test]
fn prototype_parameters_are_not_visible_elsewhere() {
    ok("int f(int a), g(int a); int h(int a) { return a; }");
    assert_eq!(codes("int f(int a); int g = a;"), ["E0304"]);
}

// ---- E0303 --------------------------------------------------------------------------------------

#[test]
fn locals_and_parameters_are_declared_once_per_scope() {
    for (src, n) in [
        ("int f(void) { int x; int x; }", 1),
        ("int f(void) { int x = 1, x = 2; }", 1),
        ("int f(int x, int x) { }", 1),
        ("int f(int x, int x);", 1),
        // parameters and the outermost block share one scope
        ("int f(int x) { int x; }", 1),
        ("int f(void) { { int x; int x; } }", 1),
        ("int f(void) { for (int x = 0, x = 1;;) ; }", 1),
    ] {
        assert_eq!(errors(src), [("E0303", nth(src, "x", n))], "{src}");
        let a = check(src);
        let first = a.diagnostics[0].secondary[0].span.start as usize;
        assert_eq!(first, nth(src, "x", 0), "{src}");
    }
    // a nested block is a new scope
    ok("int f(int x) { { int x; } { int x; } return x; }");
}

#[test]
fn local_variable_and_function_of_one_name_is_a_kind_conflict() {
    for src in [
        "int f(void) { int g; int g(void); }",
        "int f(void) { int g(void); int g; }",
        "int f(int g) { int g(void); }",
    ] {
        assert_eq!(errors(src), [("E0302", nth(src, "g", 1))], "{src}");
    }
}

// ---- E0304 --------------------------------------------------------------------------------------

#[test]
fn an_undeclared_name_is_reported_once_per_function() {
    let src = "int f(void) { u; u = u + v; { u(); } } int g(void) { u; }";
    assert_eq!(
        errors(src),
        [
            ("E0304", nth(src, "u;", 0)),
            ("E0304", nth(src, "v;", 0)),
            ("E0304", nth(src, "u;", 1)),
        ]
    );
}

#[test]
fn erroneous_occurrences_have_no_symbol() {
    let src = "int f(void) { int x; int x; u; return x; }";
    let a = check(src);
    let sym = |at: usize| a.symbol_at(Span::new(at as u32, at as u32 + 1));
    assert_eq!(sym(nth(src, "x", 1)), None);
    assert_eq!(sym(nth(src, "u;", 0)), None);
    assert_eq!(target(&a, src, "x", 2), nth(src, "x", 0));
}

#[test]
fn rendered_diagnostics_are_pinned() {
    let show = |src: &str| {
        let a = check(src);
        let file = SourceFile::new("main.c", src);
        render(&a.diagnostics[0], &file, &RenderOptions::default())
    };
    assert_eq!(
        show("int f(int a) {\n    int a;\n}\n"),
        "error[E0303]: `a` is already declared in this scope\n \
         --> main.c:2:9\n  \
         |\n\
         1 | int f(int a) {\n  \
         |           - previous declaration here\n\
         2 |     int a;\n  \
         |         ^ declared again here\n\n"
    );
    assert_eq!(
        show("int f(void) {\n    return y;\n}\n"),
        "error[E0304]: use of undeclared identifier `y`\n \
         --> main.c:2:12\n  \
         |\n\
         2 |     return y;\n  \
         |            ^ not declared in this scope\n\n"
    );
}

// ---- size and random programs -------------------------------------------------------------------

#[test]
fn long_operator_chains_do_not_nest() {
    let src = format!("int f(int a) {{ return a{}; }}", " + a".repeat(2_000));
    let a = ok(&src);
    assert_eq!(a.names.len(), 2 + 2_001);
}

/// Random nested blocks of declarations and uses, checked against a stack of maps.
#[test]
fn random_programs_match_a_model() {
    use std::collections::{HashMap, HashSet};
    let mut seed: u64 = 0x00c0_ffee_0013_5eed;
    let mut next = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let (mut errors_seen, mut uses_seen) = (0, 0);
    for _ in 0..500 {
        let mut src = String::from("int a; int f(int b) { ");
        // name -> offset of its declaration, one map per open scope
        let mut scopes = vec![HashMap::from([("a", 4)]), HashMap::from([("b", 17)])];
        let (mut want, mut uses) = (Vec::new(), Vec::new());
        let mut reported = HashSet::new();
        for _ in 0..next(40) {
            let name = ["a", "b", "c", "d"][next(4) as usize];
            match next(6) {
                0 => {
                    src.push_str("{ ");
                    scopes.push(HashMap::new());
                }
                1 if scopes.len() > 2 => {
                    src.push_str("} ");
                    scopes.pop();
                }
                2 | 3 => {
                    let at = src.len() + 4;
                    src.push_str(&format!("int {name}; "));
                    let scope = scopes.last_mut().unwrap();
                    if scope.contains_key(name) {
                        want.push(("E0303", at));
                    } else {
                        scope.insert(name, at);
                    }
                }
                _ => {
                    let at = src.len();
                    src.push_str(&format!("{name}; "));
                    match scopes.iter().rev().find_map(|s| s.get(name)) {
                        Some(decl) => uses.push((at, *decl)),
                        None if reported.insert(name) => want.push(("E0304", at)),
                        None => {}
                    }
                }
            }
        }
        src.push_str(&"}".repeat(scopes.len() - 1));
        assert_eq!(errors(&src), want, "{src}");
        let a = check(&src);
        for &(at, decl) in &uses {
            let id = a
                .symbol_at(Span::new(at as u32, at as u32 + 1))
                .expect("use is resolved");
            let got = a.symbols.symbol(id).first_declaration().start as usize;
            assert_eq!(got, decl, "use at {at} in {src}");
        }
        errors_seen += want.len();
        uses_seen += uses.len();
    }
    assert!(
        errors_seen > 100 && uses_seen > 500,
        "generator is degenerate"
    );
}

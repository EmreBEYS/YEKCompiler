//! File-level parser tests (Sprint 00-11): DECL-02 function definitions, DECL-03 prototypes,
//! `parse_translation_unit`, recovery and invariants.

use yek_ast::dump::dump_unit;
use yek_ast::ExternalDecl;
use yek_parser::parse_translation_unit;

fn u(src: &str) -> String {
    let r = parse_translation_unit(src);
    assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    dump_unit(
        r.value
            .as_ref()
            .unwrap_or_else(|| panic!("{src:?}: no value")),
    )
}

fn codes(src: &str) -> Vec<&'static str> {
    let r = parse_translation_unit(src);
    assert!(r.value.is_none(), "{src:?} should fail");
    r.diagnostics.iter().map(|d| d.code.unwrap()).collect()
}

fn msg(src: &str) -> String {
    let r = parse_translation_unit(src);
    assert!(r.value.is_none(), "{src:?} should fail");
    r.diagnostics[0].message.clone()
}

#[test]
fn empty_file() {
    assert_eq!(u(""), "");
    assert_eq!(u("  // nothing\n /* at all */ "), "");
}

#[test]
fn minimal_main() {
    assert_eq!(
        u("int main(void) { return 0; }"),
        "(fn [int] main(void) (block (return (int 0))))"
    );
    assert_eq!(u("int main() {}"), "(fn [int] main() (block))");
    assert_eq!(
        u("void f(void) { return; }"),
        "(fn [void] f(void) (block (return)))"
    );
}

#[test]
fn parameters_and_calls() {
    assert_eq!(
        u("int add(int a, int b) { return a + b; }"),
        "(fn [int] add(int a, int b) (block (return (+ (id a) (id b)))))"
    );
    assert_eq!(
        u("int sum(int n, ...) { return n; }"),
        "(fn [int] sum(int n, ...) (block (return (id n))))"
    );
}

#[test]
fn recursion() {
    let src = "int fact(int n) { if (n <= 1) return 1; return n * fact(n - 1); }";
    assert_eq!(
        u(src),
        "(fn [int] fact(int n) (block (if (<= (id n) (int 1)) (return (int 1))) \
         (return (* (id n) (call (id fact) (- (id n) (int 1)))))))"
    );
}

#[test]
fn prototypes_and_definitions_mix() {
    let r = parse_translation_unit(
        "int f(int); int g(void) { return f(1); } int f(int x) { return x; }",
    );
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let unit = r.value.unwrap();
    let kinds: Vec<bool> = unit
        .items
        .iter()
        .map(|i| matches!(i, ExternalDecl::Function(_)))
        .collect();
    assert_eq!(kinds, [false, true, true]);
    assert_eq!(
        dump_unit(&unit).lines().next().unwrap(),
        "(decl [int] f(int))"
    );
}

#[test]
fn definitions_with_bodies_of_every_statement() {
    let src = "
        int loop(int n) {
            int total = 0;
            for (int i = 0; i < n; i++) { if (i == 3) continue; total += i; }
            while (total > 100) total -= 1;
            do total++; while (total < 5);
            return total;
        }";
    let r = parse_translation_unit(src);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let ExternalDecl::Function(f) = &r.value.unwrap().items[0] else {
        panic!("not a function");
    };
    assert_eq!(f.body.items.len(), 5);
    assert_eq!(f.params().unwrap().params.len(), 1);
}

#[test]
fn spans() {
    let src = "int f(void) { return 1; }\nint g(void);\n";
    let r = parse_translation_unit(src);
    let unit = r.value.unwrap();
    assert_eq!(
        (unit.span.start as usize, unit.span.end as usize),
        (0, src.len())
    );
    let a = unit.items[0].span();
    assert_eq!(
        &src[a.start as usize..a.end as usize],
        "int f(void) { return 1; }"
    );
    let b = unit.items[1].span();
    assert_eq!(&src[b.start as usize..b.end as usize], "int g(void);");
    let ExternalDecl::Function(f) = &unit.items[0] else {
        panic!()
    };
    assert_eq!(
        &src[f.body.span.start as usize..f.body.span.end as usize],
        "{ return 1; }"
    );
}

#[test]
fn file_scope_declarations_parse_as_declarations() {
    assert_eq!(
        u("int x = 1; int y;"),
        "(decl [int] x = (int 1))\n(decl [int] y)"
    );
}

#[test]
fn definition_shape_errors() {
    // a body needs a parameter list
    assert_eq!(msg("int x { }"), "expected `,` or `;`, found `{`");
    // a missing body or semicolon
    assert_eq!(
        msg("int f(void)"),
        "expected `,` or `;`, found end of input"
    );
    assert_eq!(
        msg("int f(void) return 1;"),
        "expected `,` or `;`, found `return`"
    );
    // statements are not allowed at file scope
    assert_eq!(msg("return 0;"), "expected a declaration, found `return`");
    assert_eq!(msg("x = 1;"), "expected a declaration, found `x`");
    // K&R definitions are outside the subset
    assert_eq!(
        msg("int f(a) int a; { return a; }"),
        "expected a parameter type, found `a`"
    );
    // no implicit int
    assert_eq!(codes("main() { }"), ["E0201"]);
    // an unclosed body points at its `{`
    let r = parse_translation_unit("int f(void) { return 1;");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].secondary[0].message, "unclosed `{` here");
}

#[test]
fn errors_inside_bodies_are_reported_once_each() {
    let r = parse_translation_unit("int f(void) { x +; y +; return 1; }");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics.len(), 2, "{:?}", r.diagnostics);
}

#[test]
fn recovery_continues_with_the_next_item() {
    // a bad prototype, a bad body, then a good function: each error exactly once
    let r = parse_translation_unit(
        "int a(; int b(void) { x +; } int c(void) { return 0; } int d(int; int e(void);",
    );
    assert!(r.value.is_none());
    let c: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(c, ["E0201", "E0201", "E0201"], "{:?}", r.diagnostics);
    // a bad header before a body skips the whole body
    let r = parse_translation_unit("int f(void { x; y; } int g(void) { return 0; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
}

#[test]
fn stray_closers_terminate() {
    for src in [
        "}",
        "}}}",
        "{",
        "{ x",
        ")",
        "int",
        "int f",
        "int f(",
        "int f(void) {",
        ";;;",
        "@",
    ] {
        let r = parse_translation_unit(src);
        assert_eq!(r.value.is_some(), r.diagnostics.is_empty(), "{src:?}");
    }
}

#[test]
fn later_sprint_constructs_still_say_so() {
    assert_eq!(codes("int *f(void);"), ["E0202"]);
    assert_eq!(codes("static int f(void) { return 0; }"), ["E0202"]);
    assert_eq!(codes("int f(int *p) { return 0; }"), ["E0202"]);
    assert_eq!(codes("int f(void) { return *p; }"), ["E0202"]);
    assert_eq!(codes("struct s { int a; };"), ["E0202"]);
}

#[test]
fn lexical_errors_are_reported_once() {
    let r = parse_translation_unit("int f(void) { return @; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, Some("E0101"));
}

#[test]
fn many_functions_and_deep_nesting() {
    let src = "int f(int a) { return a; }\n".repeat(1000);
    let r = parse_translation_unit(&src);
    assert!(r.is_ok());
    assert_eq!(r.value.unwrap().items.len(), 1000);
    let n = 150;
    let src = format!(
        "void f(void) {}{}{}",
        "{ ".repeat(n),
        "return;",
        " }".repeat(n)
    );
    // `void f(void)` followed by `{ {` ... : one body with nested blocks
    assert!(parse_translation_unit(&src).is_ok());
}

#[test]
fn seeded_random_token_sequences_never_panic_and_keep_invariants() {
    let toks = [
        "int", "void", "char", "const", "f", "g", "x", "1", "=", ",", ";", "(", ")", "{", "}",
        "if", "else", "while", "return", "...", "*", "+", "@", "static",
    ];
    let shaped = [
        "int f ( void ) { return 0 ; }",
        "int g ( int a , int b ) ;",
        "int x = 1 ;",
        "void h ( ) { f ( 1 , 2 ) ; }",
        "int k ( int a ) { while ( a ) { a = a - 1 ; } return a ; }",
        "{",
        "}",
        "int f ( ;",
        "return 1 ;",
        "f ( 1 ) ;",
    ];
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let (mut ok, mut failed) = (0, 0);
    for _ in 0..20_000 {
        let src = if next() % 2 == 0 {
            let n = (next() % 6) as usize + 1;
            (0..n)
                .map(|_| shaped[(next() % shaped.len() as u64) as usize])
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            let n = (next() % 16) as usize + 1;
            (0..n)
                .map(|_| toks[(next() % toks.len() as u64) as usize])
                .collect::<Vec<_>>()
                .join(" ")
        };
        let r = parse_translation_unit(&src);
        assert_eq!(r.value.is_some(), r.diagnostics.is_empty(), "{src:?}");
        match &r.value {
            Some(unit) => {
                ok += 1;
                for w in unit.items.windows(2) {
                    assert!(w[0].span().end <= w[1].span().start, "{src:?}: overlap");
                }
                assert!(unit.span.end as usize == src.len(), "{src:?}");
            }
            None => failed += 1,
        }
    }
    assert!(
        ok > 100 && failed > 100,
        "generator is degenerate: ok={ok} failed={failed}"
    );
}

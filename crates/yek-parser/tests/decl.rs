//! Declaration parser tests (Sprint 00-08): DECL-01, errors, recovery and invariants.

use yek_ast::dump::dump_declaration;
use yek_ast::{Declaration, DeclaratorSuffix, InitializerKind};
use yek_parser::{parse_declaration, parse_declarations};

/// Parses one declaration and dumps it; panics with diagnostics on failure.
fn d(src: &str) -> String {
    let r = parse_declaration(src);
    assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    dump_declaration(
        r.value
            .as_ref()
            .unwrap_or_else(|| panic!("{src:?}: no value")),
    )
}

/// First diagnostic's (code, message) for an input that must fail.
fn err(src: &str) -> (&'static str, String) {
    let r = parse_declaration(src);
    assert!(r.value.is_none(), "{src:?} should fail");
    let first = r
        .diagnostics
        .first()
        .unwrap_or_else(|| panic!("{src:?}: no diagnostic"));
    (first.code.unwrap(), first.message.clone())
}

#[test]
fn simple_declarations() {
    assert_eq!(d("int x;"), "(decl [int] x)");
    assert_eq!(d("char c;"), "(decl [char] c)");
    assert_eq!(d("_Bool b;"), "(decl [_Bool] b)");
    assert_eq!(d("void v;"), "(decl [void] v)"); // sema rejects it
    assert_eq!(d("int;"), "(decl [int])");
}

#[test]
fn specifier_combinations_are_kept_as_written() {
    assert_eq!(d("unsigned x;"), "(decl [unsigned] x)");
    assert_eq!(d("unsigned long long x;"), "(decl [unsigned long long] x)");
    assert_eq!(d("long unsigned int x;"), "(decl [long unsigned int] x)");
    assert_eq!(d("signed char c;"), "(decl [signed char] c)");
    assert_eq!(d("short int s;"), "(decl [short int] s)");
    // the grammar is permissive; sema (Sprint 14) rejects these
    assert_eq!(d("long long long x;"), "(decl [long long long] x)");
    assert_eq!(d("short char x;"), "(decl [short char] x)");
}

#[test]
fn const_qualifier_in_any_position() {
    assert_eq!(d("const int x;"), "(decl [const int] x)");
    assert_eq!(d("int const x;"), "(decl [const int] x)");
    assert_eq!(d("const int const x;"), "(decl [const const int] x)");
    let decl = parse_declaration("int const x;").value.unwrap();
    assert!(decl.specs.is_const());
    assert!(!decl.specs.is_typedef());
    assert!(!parse_declaration("int x;").value.unwrap().specs.is_const());
}

#[test]
fn initializers() {
    assert_eq!(d("int x = 1;"), "(decl [int] x = (int 1))");
    assert_eq!(
        d("int x = 1 + 2 * 3;"),
        "(decl [int] x = (+ (int 1) (* (int 2) (int 3))))"
    );
    assert_eq!(d("int x = y = 2;"), "(decl [int] x = (= (id y) (int 2)))");
    assert_eq!(
        d("int x = a ? b : c;"),
        "(decl [int] x = (?: (id a) (id b) (id c)))"
    );
    assert_eq!(d("char c = 'a';"), "(decl [char] c = (char 97))");
    assert_eq!(
        d("int x = (1, 2);"),
        "(decl [int] x = (paren (comma (int 1) (int 2))))"
    );
}

#[test]
fn comma_in_initializer_separates_declarators() {
    assert_eq!(
        d("int a = 1, b = 2, c;"),
        "(decl [int] a = (int 1) b = (int 2) c)"
    );
    assert_eq!(d("int a, b, c;"), "(decl [int] a b c)");
}

#[test]
fn spans() {
    let src = "  const int  a = 1 + 2 , b ;";
    let decl: Declaration = parse_declaration(src).value.unwrap();
    let text = |s: yek_ast::Span| &src[s.start as usize..s.end as usize];
    assert_eq!(text(decl.span), "const int  a = 1 + 2 , b ;");
    assert_eq!(text(decl.specs.span), "const int");
    assert_eq!(text(decl.declarators[0].span), "a = 1 + 2");
    assert_eq!(text(decl.declarators[0].declarator.span), "a");
    assert_eq!(text(decl.declarators[0].declarator.name.span), "a");
    assert_eq!(text(decl.declarators[1].span), "b");
    let init = decl.declarators[0].init.as_ref().unwrap();
    assert_eq!(text(init.span), "1 + 2");
    assert!(matches!(init.kind, InitializerKind::Expr(_)));
    assert_eq!(decl.specs.storage.len(), 0);
}

#[test]
fn whitespace_and_comments_do_not_matter() {
    assert_eq!(d("int/*c*/x//line\n=\n1;"), d("int x = 1;"));
}

#[test]
fn syntax_errors() {
    assert_eq!(err("").0, "E0201");
    assert_eq!(err("x;").0, "E0201"); // no specifiers: not a declaration
    assert_eq!(err("int").0, "E0201");
    assert_eq!(err("int x").0, "E0201");
    assert_eq!(err("int x y;").0, "E0201");
    assert_eq!(err("int 5;").0, "E0201");
    assert_eq!(err("int while;").0, "E0201");
    assert_eq!(err("int x = ;").0, "E0201");
    assert_eq!(err("int x = 1,;").0, "E0201");
    assert_eq!(err("int , x;").0, "E0201");
    assert_eq!(err("int x = 1 2;").0, "E0201");
    let (_, msg) = err("int x");
    assert_eq!(msg, "expected `,` or `;`, found end of input");
    let (_, msg) = err("int 5;");
    assert_eq!(msg, "expected a declarator name, found `5`");
    // an initializer is an assignment_expr: no top-level comma
    assert_eq!(d("int x = 1, y;"), "(decl [int] x = (int 1) y)");
}

#[test]
fn trailing_tokens_are_an_error() {
    assert_eq!(err("int x; int y;").0, "E0201");
    assert_eq!(err("int x; 1").0, "E0201");
}

#[test]
fn missing_type_specifier() {
    for src in ["const x;", "const;"] {
        let (code, msg) = err(src);
        assert_eq!(code, "E0206", "{src}");
        assert_eq!(msg, "declaration has no type specifier");
    }
}

#[test]
fn invalid_assignment_target_in_initializer_is_reported() {
    assert_eq!(err("int x = a + b = c;").0, "E0203");
}

#[test]
fn later_sprint_constructs_say_so() {
    for (src, id, sprint) in [
        ("int *p;", "TYPE-06", "28"),
        ("int a[3];", "TYPE-07", "28"),
        ("int a = {1};", "DECL-06", "29"),
        ("struct s x;", "TYPE-08", "29"),
        ("enum e x;", "TYPE-09", "29"),
        ("typedef int T;", "TYPE-10", "29"),
        ("static int x;", "DECL-05", "29"),
        ("extern int x;", "DECL-05", "29"),
        ("int x, *p;", "TYPE-06", "28"),
    ] {
        let (code, msg) = err(src);
        assert_eq!(code, "E0202", "{src}");
        assert!(msg.contains(id), "{src}: {msg}");
        assert!(msg.contains(&format!("Sprint 00-{sprint}")), "{src}: {msg}");
        assert!(msg.contains("docs/c-subset.md"), "{src}: {msg}");
    }
    let (_, msg) = err("int *p;");
    assert_eq!(
        msg,
        "a pointer declarator is not supported by the parser yet (see docs/c-subset.md, TYPE-06; planned for Sprint 00-28)"
    );
}

#[test]
fn keywords_outside_the_subset_are_rejected_with_their_row() {
    for (src, kw, id) in [
        ("float x;", "float", "TYPE-11"),
        ("double x;", "double", "TYPE-11"),
        ("union u x;", "union", "TYPE-12"),
        ("volatile int x;", "volatile", "TYPE-16"),
        ("int restrict x;", "restrict", "TYPE-16"),
        ("inline int x;", "inline", "TYPE-16"),
        ("register int x;", "register", "TYPE-17"),
        ("auto int x;", "auto", "TYPE-17"),
        ("_Static_assert(1, \"\");", "_Static_assert", "TYPE-18"),
    ] {
        let (code, msg) = err(src);
        assert_eq!(code, "E0205", "{src}");
        assert_eq!(
            msg,
            format!("`{kw}` is not supported by yekc (see docs/c-subset.md, {id})"),
            "{src}"
        );
    }
}

#[test]
fn lexical_errors_are_reported_once() {
    let r = parse_declaration("int x = @;");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, Some("E0101"));

    let r = parse_declaration("int x = 1.5;");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, Some("E0102"));
}

#[test]
fn starts_declaration_classifies_the_next_token() {
    use yek_parser::Parser;
    for (src, yes) in [
        ("int x;", true),
        ("const x;", true),
        ("unsigned", true),
        ("struct s", true),
        ("typedef", true),
        ("static", true),
        ("float", true),
        ("x = 1;", false),
        ("1;", false),
        ("return 1;", false),
        ("if (x)", false),
        ("sizeof x", false),
        ("", false),
        ("*p = 1;", false),
    ] {
        assert_eq!(Parser::new(src).starts_declaration(), yes, "{src:?}");
    }
}

#[test]
fn several_declarations() {
    let r = parse_declarations("int a; char b = 'x'; const long c, d = 2;");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let items = r.value.unwrap();
    let dumps: Vec<String> = items.iter().map(dump_declaration).collect();
    assert_eq!(
        dumps,
        [
            "(decl [int] a)",
            "(decl [char] b = (char 120))",
            "(decl [const long] c d = (int 2))"
        ]
    );
    let r = parse_declarations("");
    assert_eq!(r.value.unwrap().len(), 0);
}

#[test]
fn recovery_reports_every_bad_declaration_once() {
    let r = parse_declarations("int a; int = 1; int b; int *p; char c = ; int d;");
    assert!(r.value.is_none());
    let codes: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(codes, ["E0201", "E0202", "E0201"]);
}

#[test]
fn recovery_at_end_of_input_terminates() {
    for src in [
        "int",
        "int x",
        "int x =",
        "int a; int",
        "@",
        ";;;",
        "int ; ; int",
    ] {
        let r = parse_declarations(src);
        assert!(
            r.value.is_none() == !r.diagnostics.is_empty() || r.value.is_some(),
            "{src:?}"
        );
    }
    // a stray `;` is not a declaration
    assert!(parse_declarations(";").value.is_none());
}

#[test]
fn many_declarators_and_deep_expressions() {
    let names: Vec<String> = (0..500).map(|i| format!("v{i} = {i}")).collect();
    let src = format!("int {};", names.join(", "));
    let r = parse_declaration(&src);
    assert!(r.is_ok(), "{:?}", r.diagnostics);
    assert_eq!(r.value.unwrap().declarators.len(), 500);

    let src = format!("int x = {}1{};", "(".repeat(200), ")".repeat(200));
    assert!(parse_declaration(&src).is_ok());
}

// ---- invariants over generated inputs ----------------------------------------------------

#[test]
fn seeded_random_token_sequences_never_panic_and_keep_invariants() {
    let toks = [
        "int", "char", "unsigned", "const", "long", "x", "y", "1", "'c'", "=", ",", ";", "(", ")",
        "+", "*", "[", "]", "{", "}", "struct", "static", "float", "typedef", "@", "?", ":",
    ];
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let (mut ok, mut failed) = (0, 0);
    for _ in 0..20_000 {
        // Half of the inputs follow the declaration shape (specifiers, names, initializers, `;`) so
        // that valid declarations occur; the rest is pure noise from the whole token list.
        let src = if next() % 2 == 0 {
            let specs = ["int", "const int", "unsigned long", "char const", "_Bool"];
            let parts = [
                "x", "y", "= 1", "= x + 1", ",", "= ( 2 )", "= 'c'", "=", "1",
            ];
            let mut s = specs[(next() % specs.len() as u64) as usize].to_string();
            s.push_str(" x");
            for _ in 0..(next() % 6) {
                s.push(' ');
                s.push_str(parts[(next() % parts.len() as u64) as usize]);
            }
            if next() % 4 != 0 {
                s.push_str(" ;");
            }
            s
        } else {
            let n = (next() % 12) as usize + 1;
            (0..n)
                .map(|_| toks[(next() % toks.len() as u64) as usize])
                .collect::<Vec<_>>()
                .join(" ")
        };

        let single = parse_declaration(&src);
        match &single.value {
            Some(decl) => {
                ok += 1;
                assert!(single.diagnostics.is_empty(), "{src:?}");
                assert!(decl.span.end as usize <= src.len());
                assert!(!decl.specs.types.is_empty(), "{src:?}");
                for init in &decl.declarators {
                    assert!(decl.span.start <= init.span.start && init.span.end <= decl.span.end);
                }
            }
            None => {
                failed += 1;
                assert!(
                    !single.diagnostics.is_empty(),
                    "{src:?}: failed without a diagnostic"
                );
            }
        }

        // the recovering entry point must terminate and agree about success
        let many = parse_declarations(&src);
        assert_eq!(many.value.is_some(), many.diagnostics.is_empty(), "{src:?}");
    }
    assert!(
        ok > 100 && failed > 100,
        "generator is degenerate: ok={ok} failed={failed}"
    );
}

#[test]
fn parser_codes_are_documented() {
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/diagnostics.md"
    ))
    .unwrap();
    for code in ["E0205", "E0206"] {
        assert!(
            doc.contains(&format!("| {code} |")),
            "{code} missing from docs/diagnostics.md"
        );
    }
}

// ---- function declarators and prototypes (Sprint 00-11, DECL-03) -----------------------------

#[test]
fn prototypes() {
    assert_eq!(d("int f(void);"), "(decl [int] f(void))");
    assert_eq!(d("int f();"), "(decl [int] f())");
    assert_eq!(d("int f(int);"), "(decl [int] f(int))");
    assert_eq!(d("int f(int a, char b);"), "(decl [int] f(int a, char b))");
    assert_eq!(
        d("void f(unsigned long n);"),
        "(decl [void] f(unsigned long n))"
    );
    assert_eq!(
        d("int f(const int x, int);"),
        "(decl [int] f(const int x, int))"
    );
    assert_eq!(d("int f(int a, ...);"), "(decl [int] f(int a, ...))");
    // several declarators, and a prototype next to a variable
    assert_eq!(
        d("int x = 1, f(int), y;"),
        "(decl [int] x = (int 1) f(int) y)"
    );
}

#[test]
fn parameter_list_shape() {
    let decl = parse_declaration("int f(void);").value.unwrap();
    let DeclaratorSuffix::Function(p) = &decl.declarators[0].declarator.suffixes[0] else {
        panic!("no function suffix");
    };
    assert!(p.is_void());
    assert!(!p.variadic);
    let decl = parse_declaration("int f(int a, ...);").value.unwrap();
    let DeclaratorSuffix::Function(p) = &decl.declarators[0].declarator.suffixes[0] else {
        panic!("no function suffix");
    };
    assert!(p.variadic && !p.is_void());
    assert_eq!(p.params.len(), 1);
    let decl = parse_declaration("int f();").value.unwrap();
    let DeclaratorSuffix::Function(p) = &decl.declarators[0].declarator.suffixes[0] else {
        panic!("no function suffix");
    };
    assert!(p.params.is_empty() && !p.is_void());
}

#[test]
fn prototype_spans() {
    let src = "int f(int a, char);";
    let decl = parse_declaration(src).value.unwrap();
    let d0 = &decl.declarators[0].declarator;
    assert_eq!((d0.span.start, d0.span.end), (4, 18));
    let DeclaratorSuffix::Function(p) = &d0.suffixes[0] else {
        panic!()
    };
    assert_eq!((p.span.start, p.span.end), (5, 18));
    assert_eq!((p.params[0].span.start, p.params[0].span.end), (6, 11));
    assert_eq!((p.params[1].span.start, p.params[1].span.end), (13, 17));
    assert_eq!((decl.span.start, decl.span.end), (0, 19));
}

#[test]
fn prototype_errors() {
    assert_eq!(
        err("int f(").1,
        "expected a parameter type, found end of input"
    );
    assert_eq!(
        err("int f(int").1,
        "expected `,` or `)` in the parameter list, found end of input"
    );
    assert_eq!(
        err("int f(int a b);").1,
        "expected `,` or `)` in the parameter list, found `b`"
    );
    assert_eq!(
        err("int f(int,);").1,
        "expected a parameter type, found `)`"
    );
    assert_eq!(err("int f(,);").1, "expected a parameter type, found `,`");
    assert_eq!(
        err("int f(a, b);").1,
        "expected a parameter type, found `a`"
    );
    assert_eq!(
        err("int f(...);").1,
        "`...` must follow at least one parameter"
    );
    assert_eq!(
        err("int f(int, ... int);").1,
        "expected `)` after `...`, found `int`"
    );
    assert_eq!(err("int f(const);").0, "E0206");
    assert_eq!(err("int f(float x);").0, "E0205");
    // the unclosed parenthesis is pointed at
    let r = parse_declaration("int f(int a;");
    assert_eq!(r.diagnostics[0].secondary[0].message, "unclosed `(` here");
}

#[test]
fn later_sprint_parameters_say_so() {
    for (src, id) in [
        ("int f(int *p);", "TYPE-06"),
        ("int f(int *);", "TYPE-06"),
        ("int f(int a[]);", "TYPE-07"),
        ("int f(int []);", "TYPE-07"),
        ("int f(static int a);", "DECL-05"),
        ("int f(struct s a);", "TYPE-08"),
        ("int f(int g(int));", "TYPE-06"),
    ] {
        let (code, msg) = err(src);
        assert_eq!(code, "E0202", "{src}");
        assert!(msg.contains(id), "{src}: {msg}");
    }
}

#[test]
fn function_declarations_in_a_list_recover() {
    let r = parse_declarations("int f(int); int g(; int h(void);");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
}

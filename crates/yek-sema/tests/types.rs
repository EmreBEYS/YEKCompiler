//! Type system tests (Sprint 00-14): specifiers, layout, constants, symbol types and the errors
//! E0305..E0310 (E0310 is reported by the expression checker). Inputs are parsed with the real parser.

use yek_ast::{IntLit, IntRadix};
use yek_diagnostics::{render, RenderOptions, SourceFile};
use yek_sema::{
    analyze, int_literal_type, Analysis, DataModel, FunctionType, IntType, QualType, Type,
    TypeTable,
};

use DataModel::{Llp64, Lp64};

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

/// `(code, text under the primary span)` of every error.
fn errors(src: &str) -> Vec<(&'static str, &str)> {
    check(src)
        .diagnostics
        .iter()
        .map(|d| (d.code.unwrap(), d.span.slice(src).unwrap()))
        .collect()
}

/// The displayed type of every symbol called `name`, in declaration order.
fn types_of(a: &Analysis, name: &str) -> Vec<Option<String>> {
    a.symbols
        .symbols()
        .filter(|(_, s)| s.name == name)
        .map(|(id, _)| a.type_of(id).map(|q| a.types.display(q)))
        .collect()
}

fn type_of(src: &str, name: &str) -> String {
    let all = types_of(&ok(src), name);
    assert_eq!(all.len(), 1, "{src}");
    all[0].clone().unwrap()
}

// ---- specifiers ---------------------------------------------------------------------------------

/// Every valid multiset of specifiers in the subset (ISO C17 6.7.2p2) with its type.
const VALID: [(&str, &str); 28] = [
    ("_Bool", "_Bool"),
    ("char", "char"),
    ("signed char", "signed char"),
    ("unsigned char", "unsigned char"),
    ("short", "short"),
    ("signed short", "short"),
    ("short int", "short"),
    ("signed short int", "short"),
    ("unsigned short", "unsigned short"),
    ("unsigned short int", "unsigned short"),
    ("int", "int"),
    ("signed", "int"),
    ("signed int", "int"),
    ("unsigned", "unsigned int"),
    ("unsigned int", "unsigned int"),
    ("long", "long"),
    ("signed long", "long"),
    ("long int", "long"),
    ("signed long int", "long"),
    ("unsigned long", "unsigned long"),
    ("unsigned long int", "unsigned long"),
    ("long long", "long long"),
    ("signed long long", "long long"),
    ("long long int", "long long"),
    ("signed long long int", "long long"),
    ("unsigned long long", "unsigned long long"),
    ("unsigned long long int", "unsigned long long"),
    ("void", "void"),
];

fn sorted(words: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    v.sort();
    v
}

/// Tries every sequence of up to five specifiers: exactly the permutations of `VALID` are accepted.
#[test]
fn every_specifier_sequence() {
    let table: std::collections::HashMap<Vec<String>, &str> = VALID
        .iter()
        .map(|(spec, ty)| (sorted(&spec.split(' ').collect::<Vec<_>>()), *ty))
        .collect();
    let words = [
        "void", "_Bool", "char", "short", "int", "long", "signed", "unsigned",
    ];
    let mut sequences: Vec<Vec<&str>> = vec![Vec::new()];
    let (mut valid, mut invalid) = (0, 0);
    for _ in 0..5 {
        sequences = sequences
            .iter()
            .flat_map(|s| {
                words.iter().map(|w| {
                    let mut s = s.clone();
                    s.push(w);
                    s
                })
            })
            .collect();
        // one file per length: a prototype per sequence, so that `void` is allowed too
        let mut src = String::new();
        for (i, s) in sequences.iter().enumerate() {
            src.push_str(&format!("{} f{i}(void);\n", s.join(" ")));
        }
        let a = check(&src);
        let mut bad = a.diagnostics.iter();
        for ((id, sym), s) in a.symbols.symbols().zip(&sequences) {
            let got = a.type_of(id).map(|q| a.types.display(q));
            let want = table.get(&sorted(s)).map(|ty| format!("{ty} (void)"));
            assert_eq!(got, want, "{} {}", s.join(" "), sym.name);
            if want.is_some() {
                valid += 1;
            } else {
                let d = bad.next().unwrap();
                assert_eq!(d.code, Some("E0305"));
                assert_eq!(d.span.slice(&src), Some(s.join(" ").as_str()));
                invalid += 1;
            }
        }
        assert!(bad.next().is_none());
    }
    assert_eq!(valid + invalid, 8 + 64 + 512 + 4_096 + 32_768);
    // 8 single words, 21 pairs, 33 triples and 24 quadruples name a type
    assert_eq!(valid, 86);
}

#[test]
fn const_may_stand_anywhere_and_repeat() {
    for src in [
        "const unsigned long x;",
        "unsigned const long x;",
        "unsigned long const x;",
        "const unsigned const long const x;",
    ] {
        assert_eq!(type_of(src, "x"), "const unsigned long", "{src}");
    }
}

#[test]
fn invalid_specifiers_are_reported_once_per_declaration() {
    let src = "short char a, b; int f(void) { return a + b; }";
    assert_eq!(errors(src), [("E0305", "short char")]);
    assert_eq!(types_of(&check(src), "a"), [None]);
    // in every place where specifiers are written
    for src in [
        "long char f(void);",
        "long char f(void) { }",
        "int f(long char);",
        "int f(long char a) { }",
        "int f(void) { long char a; }",
        "int f(void) { for (long char a;;) ; }",
    ] {
        assert_eq!(errors(src), [("E0305", "long char")], "{src}");
    }
}

// ---- layout and constants -----------------------------------------------------------------------

#[test]
fn layout_matches_the_documented_data_models() {
    use IntType::*;
    let sizes = |m| IntType::ALL.map(|t| t.size(m));
    assert_eq!(sizes(Lp64), [1, 1, 1, 1, 2, 2, 4, 4, 8, 8, 8, 8]);
    assert_eq!(sizes(Llp64), [1, 1, 1, 1, 2, 2, 4, 4, 4, 4, 8, 8]);
    for m in [Lp64, Llp64] {
        let range = |t: IntType| (t.min_value(m), t.max_value(m));
        assert_eq!(range(Bool), (0, 1));
        assert_eq!(range(Char), (-128, 127)); // signed on every target
        assert_eq!(range(UChar), (0, 255));
        assert_eq!(range(Short), (-32_768, 32_767));
        assert_eq!(range(Int), (i32::MIN.into(), i32::MAX.into()));
        assert_eq!(range(UInt), (0, u32::MAX.into()));
        assert_eq!(range(LongLong), (i64::MIN.into(), i64::MAX.into()));
        assert_eq!(range(ULongLong), (0, u64::MAX.into()));
    }
    assert_eq!(Long.max_value(Lp64), i64::MAX.into());
    assert_eq!(Long.max_value(Llp64), i32::MAX.into());
}

#[test]
fn integer_constants_take_the_first_type_that_fits() {
    use IntType::*;
    let ty = |value, radix, unsigned, longs, model| {
        let lit = IntLit {
            value,
            radix,
            unsigned,
            longs,
        };
        int_literal_type(&lit, model)
    };
    let (i31, u32max) = (i32::MAX as u64, u64::from(u32::MAX));
    let (i63, u64max) = (i64::MAX as u64, u64::MAX);
    let (dec, hex, oct) = (IntRadix::Decimal, IntRadix::Hex, IntRadix::Octal);
    // (value, radix, u, l) -> LP64, LLP64
    for ((value, radix, u, l), lp64, llp64) in [
        ((0, oct, false, 0), Some(Int), Some(Int)),
        ((i31, dec, false, 0), Some(Int), Some(Int)),
        ((i31 + 1, dec, false, 0), Some(Long), Some(LongLong)),
        ((i31 + 1, hex, false, 0), Some(UInt), Some(UInt)),
        ((u32max + 1, hex, false, 0), Some(Long), Some(LongLong)),
        ((u32max + 1, oct, false, 0), Some(Long), Some(LongLong)),
        ((i63 + 1, hex, false, 0), Some(ULong), Some(ULongLong)),
        ((i63 + 1, dec, false, 0), None, None),
        ((1, dec, true, 0), Some(UInt), Some(UInt)),
        ((u32max + 1, dec, true, 0), Some(ULong), Some(ULongLong)),
        ((1, dec, false, 1), Some(Long), Some(Long)),
        ((i31 + 1, hex, false, 1), Some(Long), Some(ULong)),
        ((u32max + 1, dec, false, 1), Some(Long), Some(LongLong)),
        ((1, dec, true, 1), Some(ULong), Some(ULong)),
        ((1, dec, false, 2), Some(LongLong), Some(LongLong)),
        ((i63 + 1, dec, false, 2), None, None),
        ((i63 + 1, hex, false, 2), Some(ULongLong), Some(ULongLong)),
        ((u64max, dec, true, 2), Some(ULongLong), Some(ULongLong)),
    ] {
        assert_eq!(
            ty(value, radix, u, l, Lp64),
            lp64,
            "{value} {radix:?} {u} {l}"
        );
        assert_eq!(
            ty(value, radix, u, l, Llp64),
            llp64,
            "{value} {radix:?} {u} {l}"
        );
    }
}

#[test]
fn types_are_interned() {
    let mut t = TypeTable::new();
    let int = t.intern(Type::Int(IntType::Int));
    let long = t.intern(Type::Int(IntType::Long));
    let void = t.intern(Type::Void);
    let f = |params: Vec<_>, variadic| {
        Type::Function(FunctionType {
            ret: void,
            params,
            variadic,
        })
    };
    assert_ne!(int, long);
    assert_eq!(int, t.intern(Type::Int(IntType::Int)));
    let a = t.intern(f(vec![int, long], false));
    assert_eq!(a, t.intern(f(vec![int, long], false)));
    assert_ne!(a, t.intern(f(vec![long, int], false)));
    let v = t.intern(f(vec![int, long], true));
    assert_ne!(a, v);
    assert_eq!(t.display(QualType::unqualified(v)), "void (int, long, ...)");
    assert_eq!(t.size_of(long, Lp64), Some(8));
    assert_eq!(t.size_of(long, Llp64), Some(4));
    assert_eq!(t.size_of(void, Lp64), None);
    assert_eq!(t.size_of(a, Lp64), None);
}

// ---- types of symbols ---------------------------------------------------------------------------

#[test]
fn every_symbol_has_its_declared_type() {
    let src = "unsigned g; long f(char a, const short b, ...);\n\
               void h(_Bool c) { const int d = 1; for (long long e = 0;;) { signed char i; } }\n";
    for (name, want) in [
        ("g", "unsigned int"),
        ("f", "long (char, short, ...)"),
        ("a", "char"),
        ("b", "const short"),
        ("h", "void (_Bool)"),
        ("c", "_Bool"),
        ("d", "const int"),
        ("e", "long long"),
        ("i", "signed char"),
    ] {
        assert_eq!(type_of(src, name), want);
    }
    let a = ok(src);
    assert!(a.symbols.symbols().all(|(id, _)| a.type_of(id).is_some()));
}

#[test]
fn declarators_of_one_declaration_share_the_specifiers() {
    let src = "const long x, f(int);";
    assert_eq!(type_of(src, "x"), "const long");
    // a qualifier on a return type is dropped (ISO C17 6.7.6.3p5)
    assert_eq!(type_of(src, "f"), "long (int)");
}

// ---- E0306 void ---------------------------------------------------------------------------------

#[test]
fn void_objects_are_rejected() {
    for (src, at) in [
        ("void x;", "x"),
        ("const void x;", "x"),
        ("int f(void) { void x; }", "x"),
        ("int f(void a);", "void a"),
        ("int f(void a) { }", "void a"),
        ("int f(const void);", "const void"),
        ("int f(int, void);", "void"),
        ("int f(void, ...);", "void"),
    ] {
        assert_eq!(errors(src), [("E0306", at)], "{src}");
    }
    assert_eq!(
        errors("int f(void, void);"),
        [("E0306", "void"), ("E0306", "void")]
    );
    ok("void f(void); void g() { }");
}

// ---- E0307, E0308 -------------------------------------------------------------------------------

#[test]
fn functions_are_not_initialized_and_do_not_return_functions() {
    assert_eq!(errors("int f(void) = 1;"), [("E0307", "1")]);
    assert_eq!(errors("int g(void) { int f(void) = 1; }"), [("E0307", "1")]);
    assert_eq!(errors("int f(void)(int);"), [("E0308", "(int)")]);
    assert_eq!(errors("int f(void)(int)(char);"), [("E0308", "(int)")]);
}

// ---- E0309 conflicting types --------------------------------------------------------------------

#[test]
fn agreeing_declarations_are_accepted() {
    for src in [
        "int x; signed x; int signed x = 1;",
        "const int x; int const x;",
        "int f(int a, long); int f(int, long int b);",
        // top-level qualifiers of parameters do not matter
        "int f(int); int f(const int a) { return a; }",
        "const int f(void); int f(void);",
        "int f(); int f(void) { return 0; }",
        "int f(int, ...); int f(int a, ...);",
        "int f(int); int g(void) { int f(int); return f(1); }",
        // a local variable is unrelated to the file-scope one
        "int x; void f(void) { long x; } void g(char x) { }",
    ] {
        ok(src);
    }
}

#[test]
fn disagreeing_declarations_are_reported() {
    for src in [
        "int x; long x;",
        "char x; signed char x;",
        "int x; const int x;",
        "int x(void); long x(void);",
        "int x(void); long x(void) { }",
        "int x(int) ; int x(long);",
        "int x(int) ; int x(int, int);",
        "int x(int) ; int x(int, ...);",
        "int x(void) { } int x(int);",
        "int x(int); void f(void) { int x(void); }",
        "void f(void) { int x(void); } int x(int);",
        "void f(void) { int x(void); } void g(void) { int x(int); }",
    ] {
        let a = check(src);
        assert_eq!(errors(src), [("E0309", "x")], "{src}");
        let d = &a.diagnostics[0];
        // it points at the second declaration, and at the first as the previous one
        assert_eq!(d.span.start as usize, src.rfind('x').unwrap(), "{src}");
        let first = d.secondary[0].span.start as usize;
        assert_eq!(first, src.find('x').unwrap(), "{src}");
        assert!(d.notes.is_empty(), "{src}");
    }
    // the symbol keeps its first type
    assert_eq!(
        types_of(&check("int x; long x;"), "x"),
        [Some("int".to_owned())]
    );
}

#[test]
fn empty_parentheses_are_explained() {
    // valid C17 (no prototype), but `()` is `(void)` in the subset
    let a = check("int f(); int f(int a) { return a; }");
    assert_eq!(a.diagnostics.len(), 1);
    assert_eq!(a.diagnostics[0].code, Some("E0309"));
    assert!(a.diagnostics[0].notes[0].contains("DECL-09"));
}

#[test]
fn one_mistake_gives_one_error() {
    for (src, code) in [
        // a kind conflict is not a type conflict too
        ("int x; int x(void);", "E0302"),
        ("void f(void) { int x(void); } int x;", "E0302"),
        // nor is a redefinition, or a local declared twice
        ("int f(void) { } long f(void) { }", "E0301"),
        ("void f(void) { int x; long x; }", "E0303"),
        // an invalid type is not compared
        ("short char x; int x;", "E0305"),
        ("int f(void a); int f(int a);", "E0306"),
    ] {
        let got: Vec<_> = errors(src).into_iter().map(|(c, _)| c).collect();
        assert_eq!(got, [code], "{src}");
    }
}

#[test]
fn errors_are_in_source_order() {
    let src =
        "int f(int); long f(void a, short char b) { } void x; int g(int); long g(int c) { c = u; }";
    let starts: Vec<_> = check(src)
        .diagnostics
        .iter()
        .map(|d| d.span.start)
        .collect();
    assert_eq!(starts.len(), 5);
    assert!(starts.is_sorted(), "{starts:?}");
}

// ---- E0310 const --------------------------------------------------------------------------------

#[test]
fn const_objects_are_not_modified() {
    for op in [
        "x = 1", "x += 1", "x -= 1", "x *= 1", "x /= 1", "x %= 1", "x <<= 1", "x >>= 1", "x &= 1",
        "x ^= 1", "x |= 1", "++x", "--x", "x++", "x--", "(x) = 1", "((x))++",
    ] {
        for src in [
            format!("const int x = 0; void f(void) {{ {op}; }}"),
            format!("void f(void) {{ const int x = 0; {op}; }}"),
            format!("void f(const int x) {{ {op}; }}"),
        ] {
            assert_eq!(errors(&src), [("E0310", "x")], "{src}");
        }
        // without `const` it is fine
        ok(&format!("void f(int x) {{ {op}; }}"));
    }
}

#[test]
fn only_the_modified_object_matters() {
    ok("void f(const int c) { int x = c; x = c; x += c; c + 1; -c; c == 1; }");
    // shadowing decides which `x` is meant
    ok("const int x; void f(void) { int x; x = 1; }");
    assert_eq!(
        errors("int x; void f(void) { x = 1; { const int x = 2; x = 3; } x = 4; }"),
        [("E0310", "x")]
    );
    // nested assignments are all checked
    assert_eq!(
        errors("void f(int a, const int b, const int c) { a = b = c = 1; }"),
        [("E0310", "b"), ("E0310", "c")]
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
        show("int f(char);\nlong f(char c) { return c; }\n"),
        "error[E0309]: conflicting types for `f`\n \
         --> main.c:2:6\n  \
         |\n\
         1 | int f(char);\n  \
         |     - previously declared as `int (char)`\n\
         2 | long f(char c) { return c; }\n  \
         |      ^ declared here as `long (char)`\n\n"
    );
    assert_eq!(
        show("void f(const int n) {\n    n = 1;\n}\n"),
        "error[E0310]: cannot modify const parameter `n`\n \
         --> main.c:2:5\n  \
         |\n\
         1 | void f(const int n) {\n  \
         |                  - declared `const` here\n\
         2 |     n = 1;\n  \
         |     ^ modified here\n\n"
    );
    assert_eq!(
        show("long long long x;\n"),
        "error[E0305]: invalid combination of type specifiers `long long long`\n \
         --> main.c:1:1\n  \
         |\n\
         1 | long long long x;\n  \
         | ^^^^^^^^^^^^^^ does not name a type\n\n"
    );
}

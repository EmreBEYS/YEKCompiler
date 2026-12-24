//! File-scope declaration tests (Sprint 00-12): functions, prototypes, file-scope variables, redefinitions
//! (E0301) and kind conflicts (E0302). Inputs are parsed with the real parser.

use yek_ast::{
    DeclSpecs, Declaration, Declarator, ExternalDecl, Ident, InitDeclarator, Spanned, StorageClass,
    TranslationUnit, TypeSpecifier,
};
use yek_diagnostics::{render, RenderOptions, SourceFile, Span};
use yek_sema::{analyze, Analysis, DataModel, Namespace, ScopeId, SymbolKind};

fn parse(src: &str) -> TranslationUnit {
    let r = yek_parser::parse_translation_unit(src);
    assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    r.value.unwrap()
}

fn ok(src: &str) -> Analysis {
    let a = analyze(&parse(src), DataModel::Lp64);
    assert!(a.is_ok(), "{src:?}: {:?}", a.diagnostics);
    a
}

fn codes(src: &str) -> Vec<&'static str> {
    let a = analyze(&parse(src), DataModel::Lp64);
    a.diagnostics.iter().map(|d| d.code.unwrap()).collect()
}

/// The text a span covers.
fn text(src: &str, span: Span) -> &str {
    span.slice(src).unwrap()
}

fn kind_of(a: &Analysis, name: &str) -> SymbolKind {
    let id = a.symbols.lookup(name, Namespace::Ordinary).unwrap();
    a.symbols.symbol(id).kind
}

#[test]
fn empty_file_has_an_empty_file_scope() {
    let a = ok("");
    assert!(a.symbols.is_empty());
    assert_eq!(a.symbols.scopes().len(), 1);
}

#[test]
fn functions_and_variables_are_entered_in_order() {
    let src = "int g = 1;\nint f(int a);\nint main(void) { return f(g); }\nlong h, k = 2;\n";
    let a = ok(src);
    let file = a.symbols.scope(ScopeId::FILE);
    let names: Vec<_> = file
        .symbols
        .iter()
        .map(|id| a.symbols.symbol(*id))
        .map(|s| (s.name.as_str(), s.kind))
        .collect();
    assert_eq!(
        names,
        [
            ("g", SymbolKind::Variable),
            ("f", SymbolKind::Function),
            ("main", SymbolKind::Function),
            ("h", SymbolKind::Variable),
            ("k", SymbolKind::Variable),
        ]
    );
    // a parameter name is not visible in the file scope
    assert_eq!(a.symbols.lookup("a", Namespace::Ordinary), None);
    assert_eq!(file.span, Span::new(0, src.len() as u32));
}

#[test]
fn declaration_spans_point_at_names() {
    let src = "int f(void);\nint f(void) { return 0; }\nint x;\nint x = 3;\n";
    let a = ok(src);
    let f = a
        .symbols
        .symbol(a.symbols.lookup("f", Namespace::Ordinary).unwrap());
    assert_eq!(f.declarations.len(), 2);
    assert!(f.declarations.iter().all(|d| text(src, *d) == "f"));
    assert_eq!(f.definition, Some(f.declarations[1]));
    let x = a
        .symbols
        .symbol(a.symbols.lookup("x", Namespace::Ordinary).unwrap());
    assert_eq!(x.declarations.len(), 2);
    assert_eq!(x.definition, Some(x.declarations[1]));
    assert_eq!(text(src, x.definition.unwrap()), "x");
}

#[test]
fn prototypes_may_repeat_before_and_after_the_definition() {
    let a = ok("int f(int);\nint f(int a);\nint f(int b) { return b; }\nint f(int c);\n");
    let f = a
        .symbols
        .symbol(a.symbols.lookup("f", Namespace::Ordinary).unwrap());
    assert_eq!(f.declarations.len(), 4);
    assert!(f.is_defined());
}

#[test]
fn a_prototype_alone_is_not_a_definition() {
    let a = ok("int f(void);");
    let f = a
        .symbols
        .symbol(a.symbols.lookup("f", Namespace::Ordinary).unwrap());
    assert_eq!(f.kind, SymbolKind::Function);
    assert!(!f.is_defined());
}

#[test]
fn tentative_definitions_are_allowed() {
    // ISO C17 6.9.2: any number of declarations without an initializer, at most one with
    for src in [
        "int x; int x;",
        "int x; int x = 1;",
        "int x = 1; int x;",
        "int x; int x = 1; int x;",
    ] {
        let a = ok(src);
        assert_eq!(a.symbols.len(), 1, "{src}");
        assert_eq!(kind_of(&a, "x"), SymbolKind::Variable);
    }
    let a = ok("int x;");
    let x = a
        .symbols
        .symbol(a.symbols.lookup("x", Namespace::Ordinary).unwrap());
    assert!(
        !x.is_defined(),
        "a tentative definition records no initializer"
    );
}

#[test]
fn mixed_declarators_in_one_declaration() {
    let a = ok("int f(int), x, g(void), y = 2;");
    assert_eq!(kind_of(&a, "f"), SymbolKind::Function);
    assert_eq!(kind_of(&a, "x"), SymbolKind::Variable);
    assert_eq!(kind_of(&a, "g"), SymbolKind::Function);
    assert_eq!(kind_of(&a, "y"), SymbolKind::Variable);
}

#[test]
fn recursion_and_mutual_recursion_declare_cleanly() {
    ok("int fact(int n) { if (n < 2) return 1; return n * fact(n - 1); }");
    ok("int odd(int n);\nint even(int n) { return n == 0 ? 1 : odd(n - 1); }\nint odd(int n) { return n == 0 ? 0 : even(n - 1); }");
}

// ---- E0301 redefinition -------------------------------------------------------------------------

#[test]
fn second_function_body_is_a_redefinition() {
    let src = "int f(void) { return 0; }\nint f(void) { return 1; }\n";
    let a = analyze(&parse(src), DataModel::Lp64);
    assert_eq!(a.diagnostics.len(), 1);
    let d = &a.diagnostics[0];
    assert_eq!(d.code, Some("E0301"));
    assert_eq!(d.message, "redefinition of function `f`");
    assert_eq!(d.label.as_deref(), Some("redefined here"));
    assert_eq!(d.span.start, 30);
    assert_eq!(text(src, d.span), "f");
    assert_eq!(d.secondary.len(), 1);
    assert_eq!(d.secondary[0].span, Span::new(4, 5));
    assert_eq!(d.secondary[0].message, "previous definition here");
    // the first definition stays the recorded one
    let f = a
        .symbols
        .symbol(a.symbols.lookup("f", Namespace::Ordinary).unwrap());
    assert_eq!(f.definition, Some(Span::new(4, 5)));
    assert_eq!(f.declarations, vec![Span::new(4, 5)]);
}

#[test]
fn second_initializer_is_a_redefinition() {
    let src = "int x = 1;\nint x = 2;";
    let a = analyze(&parse(src), DataModel::Lp64);
    assert_eq!(codes(src), ["E0301"]);
    assert_eq!(a.diagnostics[0].message, "redefinition of variable `x`");
    assert_eq!(a.diagnostics[0].span, Span::new(15, 16));
    assert_eq!(a.diagnostics[0].secondary[0].span, Span::new(4, 5));
}

#[test]
fn every_extra_definition_is_reported_against_the_first() {
    let src = "int f(void) { return 0; } int f(void) { return 1; } int f(void) { return 2; }";
    let a = analyze(&parse(src), DataModel::Lp64);
    assert_eq!(codes(src), ["E0301", "E0301"]);
    for d in &a.diagnostics {
        assert_eq!(d.secondary[0].span, Span::new(4, 5));
    }
}

// ---- E0302 different kind -----------------------------------------------------------------------

#[test]
fn variable_then_function_is_a_kind_conflict() {
    let src = "int x;\nint x(void);";
    let a = analyze(&parse(src), DataModel::Lp64);
    assert_eq!(codes(src), ["E0302"]);
    let d = &a.diagnostics[0];
    assert_eq!(d.message, "`x` redeclared as a different kind of symbol");
    assert_eq!(d.label.as_deref(), Some("declared here as a function"));
    assert_eq!(d.span, Span::new(11, 12));
    assert_eq!(d.secondary[0].span, Span::new(4, 5));
    assert_eq!(d.secondary[0].message, "previously declared as a variable");
    // the symbol keeps its first kind
    assert_eq!(kind_of(&a, "x"), SymbolKind::Variable);
}

#[test]
fn function_then_variable_is_a_kind_conflict() {
    for src in [
        "int f(void); int f;",
        "int f(void) { return 0; } int f = 1;",
        "int f(void) { return 0; } int f(void), f;",
    ] {
        assert_eq!(codes(src), ["E0302"], "{src}");
    }
    let a = analyze(
        &parse("int main(void) { return 0; }\nint main;"),
        DataModel::Lp64,
    );
    assert_eq!(
        a.diagnostics[0].label.as_deref(),
        Some("declared here as a variable")
    );
    assert_eq!(
        a.diagnostics[0].secondary[0].message,
        "previously declared as a function"
    );
}

#[test]
fn conflicts_point_at_the_first_declaration() {
    let src = "int f(void);\nint f(void) { return 0; }\nint f;";
    let a = analyze(&parse(src), DataModel::Lp64);
    assert_eq!(codes(src), ["E0302"]);
    assert_eq!(a.diagnostics[0].secondary[0].span, Span::new(4, 5));
}

#[test]
fn several_errors_are_reported_in_source_order() {
    let src = "int a = 1; int a = 2; int b; int b(void); int c(void) { return 0; } int c(void) { return 1; }";
    let a = analyze(&parse(src), DataModel::Lp64);
    assert_eq!(codes(src), ["E0301", "E0302", "E0301"]);
    let starts: Vec<_> = a.diagnostics.iter().map(|d| d.span.start).collect();
    let mut sorted = starts.clone();
    sorted.sort_unstable();
    assert_eq!(starts, sorted);
    // the table is still filled after errors
    assert_eq!(a.symbols.len(), 3);
}

#[test]
fn locals_and_parameters_do_not_clash_with_file_scope() {
    ok("int x; int f(int x) { int f = x; return f; }");
    ok("int a(int b); int b(int a);");
}

#[test]
fn rendered_diagnostic_is_pinned() {
    let src = "int f(void) { return 0; }\nint f(void) { return 1; }\n";
    let a = analyze(&parse(src), DataModel::Lp64);
    let file = SourceFile::new("main.c", src);
    assert_eq!(
        render(&a.diagnostics[0], &file, &RenderOptions::default()),
        "error[E0301]: redefinition of function `f`\n \
         --> main.c:2:5\n  \
         |\n\
         1 | int f(void) { return 0; }\n  \
         |     - previous definition here\n\
         2 | int f(void) { return 1; }\n  \
         |     ^ redefined here\n\n"
    );
    let src = "int x = 0;\nint x(void);\n";
    let a = analyze(&parse(src), DataModel::Lp64);
    let file = SourceFile::new("main.c", src);
    assert_eq!(
        render(&a.diagnostics[0], &file, &RenderOptions::default()),
        "error[E0302]: `x` redeclared as a different kind of symbol\n \
         --> main.c:2:5\n  \
         |\n\
         1 | int x = 0;\n  \
         |     - previously declared as a variable\n\
         2 | int x(void);\n  \
         |     ^ declared here as a function\n\n"
    );
}

// ---- hand-built trees for forms the parser does not accept yet (typedef, Sprint 00-29) ----------

fn ident(name: &str, at: u32) -> Ident {
    Ident::new(name, Span::new(at, at + name.len() as u32))
}

fn typedef_decl(name: &str, at: u32, typedef: bool) -> ExternalDecl {
    let sp = Span::new(at, at + 1);
    let mut specs = DeclSpecs {
        types: vec![Spanned {
            node: TypeSpecifier::Int,
            span: sp,
        }],
        span: sp,
        ..DeclSpecs::default()
    };
    if typedef {
        specs.storage.push(Spanned {
            node: StorageClass::Typedef,
            span: sp,
        });
    }
    let name = ident(name, at);
    ExternalDecl::Declaration(Declaration {
        specs,
        declarators: vec![InitDeclarator {
            declarator: Declarator {
                pointers: Vec::new(),
                name: name.clone(),
                suffixes: Vec::new(),
                span: name.span,
            },
            init: None,
            span: name.span,
        }],
        span: sp,
    })
}

#[test]
fn typedef_names_are_ordinary_symbols() {
    let unit = TranslationUnit {
        items: vec![
            typedef_decl("T", 0, true),
            typedef_decl("T", 10, true),
            typedef_decl("T", 20, false),
        ],
        span: Span::new(0, 30),
    };
    let a = analyze(&unit, DataModel::Lp64);
    // repeating a typedef is allowed (C11); then a variable named T conflicts
    let codes: Vec<_> = a.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(codes, ["E0302"]);
    assert_eq!(
        a.diagnostics[0].secondary[0].message,
        "previously declared as a typedef name"
    );
    let t = a
        .symbols
        .symbol(a.symbols.lookup("T", Namespace::Ordinary).unwrap());
    assert_eq!(t.kind, SymbolKind::Typedef);
    assert_eq!(t.declarations.len(), 2);
    assert!(!t.is_defined());
}

#[test]
fn many_functions() {
    let mut src = String::new();
    for i in 0..1_000 {
        src.push_str(&format!(
            "int f{i}(int a);\nint f{i}(int a) {{ return a + {i}; }}\n"
        ));
    }
    let a = ok(&src);
    let file = &a.symbols.scope(ScopeId::FILE).symbols;
    assert_eq!(file.len(), 1_000);
    assert!(file
        .iter()
        .map(|id| a.symbols.symbol(*id))
        .all(|s| s.is_defined() && s.declarations.len() == 2));
}

/// Seeded random files built from a few names: the pass must agree with a simple model of the rules.
#[test]
fn random_files_match_a_model() {
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Item {
        Proto,
        Def,
        Var,
        VarInit,
    }
    let mut seed: u64 = 0x00c0_ffee_0012_5eed;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let names = ["a", "b", "c"];
    let mut seen_errors = 0;
    for _ in 0..500 {
        let mut src = String::new();
        let mut want = Vec::new();
        // per name: (is_function, defined)
        let mut model: std::collections::HashMap<&str, (bool, bool)> = Default::default();
        for _ in 0..(next() % 8) {
            let name = names[(next() % 3) as usize];
            let item = [Item::Proto, Item::Def, Item::Var, Item::VarInit][(next() % 4) as usize];
            src.push_str(&match item {
                Item::Proto => format!("int {name}(void);\n"),
                Item::Def => format!("int {name}(void) {{ return 0; }}\n"),
                Item::Var => format!("int {name};\n"),
                Item::VarInit => format!("int {name} = 1;\n"),
            });
            let is_fn = matches!(item, Item::Proto | Item::Def);
            let defines = matches!(item, Item::Def | Item::VarInit);
            match model.get_mut(name) {
                None => {
                    model.insert(name, (is_fn, defines));
                }
                Some((f, _)) if *f != is_fn => want.push("E0302"),
                Some((_, d)) if *d && defines => want.push("E0301"),
                Some((_, d)) => *d |= defines,
            }
        }
        let got = codes(&src);
        assert_eq!(got, want, "{src}");
        seen_errors += got.len();
    }
    assert!(seen_errors > 100, "generator is degenerate");
}

#[test]
fn sema_codes_are_documented() {
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/diagnostics.md"
    ))
    .unwrap();
    for n in 301..=325 {
        let code = format!("E0{n}");
        assert!(
            doc.contains(&format!("| {code} | sema |")),
            "{code} missing from docs/diagnostics.md"
        );
    }
}

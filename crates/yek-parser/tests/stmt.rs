//! Statement parser tests (Sprints 00-09 to 00-11): STMT-01 .. STMT-07, errors, recovery and invariants.

use yek_ast::dump::{dump_declaration, dump_stmt};
use yek_ast::{BlockItem, Span, StmtKind};
use yek_parser::{parse_block_items, parse_statement, Parser};

/// Parses one statement and dumps it; panics with diagnostics on failure.
fn s(src: &str) -> String {
    let r = parse_statement(src);
    assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    dump_stmt(
        r.value
            .as_ref()
            .unwrap_or_else(|| panic!("{src:?}: no value")),
    )
}

/// Codes of all diagnostics for an input that must fail.
fn codes(src: &str) -> Vec<&'static str> {
    let r = parse_statement(src);
    assert!(r.value.is_none(), "{src:?} should fail");
    r.diagnostics.iter().map(|d| d.code.unwrap()).collect()
}

/// First diagnostic's message for an input that must fail.
fn msg(src: &str) -> String {
    let r = parse_statement(src);
    assert!(r.value.is_none(), "{src:?} should fail");
    r.diagnostics[0].message.clone()
}

fn dump_item(i: &BlockItem) -> String {
    match i {
        BlockItem::Decl(d) => dump_declaration(d),
        BlockItem::Stmt(s) => dump_stmt(s),
    }
}

#[test]
fn expression_and_null_statements() {
    assert_eq!(s(";"), "(empty)");
    assert_eq!(s("x;"), "(expr (id x))");
    assert_eq!(s("x = 1;"), "(expr (= (id x) (int 1)))");
    assert_eq!(s("i++;"), "(expr (post++ (id i)))");
    assert_eq!(
        s("a = 1, b = 2;"),
        "(expr (comma (= (id a) (int 1)) (= (id b) (int 2))))"
    );
    assert_eq!(s("1 + 2 * 3;"), "(expr (+ (int 1) (* (int 2) (int 3))))");
}

#[test]
fn compound_statements() {
    assert_eq!(s("{}"), "(block)");
    assert_eq!(s("{;}"), "(block (empty))");
    assert_eq!(s("{ x; y; }"), "(block (expr (id x)) (expr (id y)))");
    assert_eq!(s("{ { } { x; } }"), "(block (block) (block (expr (id x))))");
}

#[test]
fn declarations_and_statements_mix() {
    assert_eq!(
        s("{ int x = 1; x = x + 1; int y; y = x; }"),
        "(block (decl [int] x = (int 1)) (expr (= (id x) (+ (id x) (int 1)))) (decl [int] y) (expr (= (id y) (id x))))"
    );
    assert_eq!(
        s("{ const unsigned a = 1, b; }"),
        "(block (decl [const unsigned] a = (int 1) b))"
    );
}

#[test]
fn if_and_else() {
    assert_eq!(s("if (x) y;"), "(if (id x) (expr (id y)))");
    assert_eq!(
        s("if (x) y; else z;"),
        "(if (id x) (expr (id y)) (expr (id z)))"
    );
    assert_eq!(s("if (x) ;"), "(if (id x) (empty))");
    assert_eq!(s("if (x) {} else {}"), "(if (id x) (block) (block))");
    assert_eq!(
        s("if (a, b) x;"),
        "(if (comma (id a) (id b)) (expr (id x)))"
    );
    assert_eq!(
        s("if (a) { int t = 1; t++; }"),
        "(if (id a) (block (decl [int] t = (int 1)) (expr (post++ (id t)))))"
    );
}

#[test]
fn dangling_else_binds_to_the_nearest_if() {
    assert_eq!(
        s("if (a) if (b) x; else y;"),
        "(if (id a) (if (id b) (expr (id x)) (expr (id y))))"
    );
    assert_eq!(
        s("if (a) { if (b) x; } else y;"),
        "(if (id a) (block (if (id b) (expr (id x)))) (expr (id y)))"
    );
    assert_eq!(
        s("if (a) x; else if (b) y; else z;"),
        "(if (id a) (expr (id x)) (if (id b) (expr (id y)) (expr (id z))))"
    );
}

#[test]
fn spans() {
    let src = "  if ( a ) { x ; }  else  y ;  ";
    let st = parse_statement(src).value.unwrap();
    let text = |sp: Span| &src[sp.start as usize..sp.end as usize];
    assert_eq!(text(st.span), "if ( a ) { x ; }  else  y ;");
    let StmtKind::If {
        cond,
        then,
        otherwise,
    } = &st.kind
    else {
        panic!("not an if");
    };
    assert_eq!(text(cond.span), "a");
    assert_eq!(text(then.span), "{ x ; }");
    assert_eq!(text(otherwise.as_ref().unwrap().span), "y ;");
    let StmtKind::Compound(b) = &then.kind else {
        panic!("not a block");
    };
    assert_eq!(text(b.items[0].span()), "x ;");

    let src = "{ int a ; ; }";
    let StmtKind::Compound(b) = parse_statement(src).value.unwrap().kind else {
        panic!()
    };
    assert_eq!(text_of(src, b.span), "{ int a ; ; }");
    assert_eq!(text_of(src, b.items[0].span()), "int a ;");
    assert_eq!(text_of(src, b.items[1].span()), ";");
}

fn text_of(src: &str, sp: Span) -> &str {
    &src[sp.start as usize..sp.end as usize]
}

#[test]
fn whitespace_and_comments_do_not_matter() {
    assert_eq!(s("if/*c*/(x)//line\ny;else{}"), s("if (x) y; else { }"));
}

#[test]
fn syntax_errors() {
    assert_eq!(codes(""), ["E0201"]);
    assert_eq!(codes("x"), ["E0201"]);
    assert_eq!(msg("x"), "expected `;`, found end of input");
    assert_eq!(msg("x y;"), "expected `;`, found `y`");
    assert_eq!(codes("else x;"), ["E0201"]);
    assert_eq!(msg("else x;"), "expected an expression, found `else`");
    assert_eq!(codes("if x;"), ["E0201"]);
    assert_eq!(msg("if x;"), "expected `(` after `if`, found `x`");
    assert_eq!(msg("if (x y;"), "expected `)`, found `y`");
    assert_eq!(codes("if () x;"), ["E0201"]);
    assert_eq!(codes("if (x)"), ["E0201"]);
    assert_eq!(codes("if (x) else y;"), ["E0201"]);
    assert_eq!(codes("if (x) y; else"), ["E0201"]);
    assert_eq!(codes(")"), ["E0201"]);
    assert_eq!(codes("x; y;"), ["E0201"]); // trailing statement
    assert_eq!(msg("x; y;"), "expected end of statement, found `y`");
    // a declaration is not a statement: `if (x) int y;`
    assert_eq!(codes("if (x) int y;"), ["E0201"]);
}

#[test]
fn unclosed_block_points_at_the_open_brace() {
    let r = parse_statement("{ x;");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics.len(), 1);
    let d = &r.diagnostics[0];
    assert_eq!(d.message, "expected `}`, found end of input");
    assert_eq!(d.secondary.len(), 1);
    assert_eq!(d.secondary[0].message, "unclosed `{` here");
    assert_eq!(d.secondary[0].span, Span::new(0, 1));
    // a stray closing brace
    assert_eq!(codes("}"), ["E0201"]);
}

#[test]
fn invalid_assignment_target_is_reported() {
    assert_eq!(codes("a + b = c;"), ["E0203"]);
}

#[test]
fn later_sprint_statements_say_so() {
    // `return` was the last statement waiting for a later sprint (Sprint 00-11); expressions still wait
    for (src, id, sprint) in [
        ("*p;", "EXPR-12", "28"),
        ("a[1];", "EXPR-12", "28"),
        ("return *p;", "EXPR-12", "28"),
        ("while (x) return a.b;", "EXPR-13", "29"),
    ] {
        let r = parse_statement(src);
        assert!(r.value.is_none(), "{src}");
        let d = &r.diagnostics[0];
        assert_eq!(d.code, Some("E0202"), "{src}");
        assert!(d.message.contains(id), "{src}: {}", d.message);
        assert!(
            d.message.contains(&format!("Sprint 00-{sprint}")),
            "{src}: {}",
            d.message
        );
        assert!(d.message.contains("docs/c-subset.md"), "{src}");
    }
}

#[test]
fn statements_outside_the_subset_are_rejected_with_their_row() {
    for (src, what, id) in [
        ("switch (x) {}", "`switch`", "STMT-08"),
        ("case 1: x;", "`case`", "STMT-08"),
        ("default: x;", "`default`", "STMT-08"),
        ("goto done;", "`goto`", "STMT-09"),
        ("done: x;", "a label", "STMT-09"),
        ("{ done: ; }", "a label", "STMT-09"),
    ] {
        let r = parse_statement(src);
        assert!(r.value.is_none(), "{src}");
        assert_eq!(r.diagnostics[0].code, Some("E0207"), "{src}");
        assert_eq!(
            r.diagnostics[0].message,
            format!("{what} is not supported by yekc (see docs/c-subset.md, {id})"),
            "{src}"
        );
    }
    // a conditional expression with a colon is not a label
    assert_eq!(s("a ? b : c;"), "(expr (?: (id a) (id b) (id c)))");
}

#[test]
fn lexical_errors_are_reported_once() {
    let r = parse_statement("x = @;");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, Some("E0101"));
}

// ---- recovery ----------------------------------------------------------------------------

#[test]
fn block_recovery_reports_every_bad_item_once() {
    let r = parse_statement("{ x; y +; int a; 1 2; *z; ok; }");
    assert!(r.value.is_none());
    let codes: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(codes, ["E0201", "E0201", "E0202"]);
}

#[test]
fn nested_block_recovery_does_not_cascade() {
    // the inner block fails but resynchronises at its own `}`: the outer error is reported separately
    let r = parse_statement("{ { a +; } b +; }");
    let codes: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(codes, ["E0201", "E0201"]);

    // an `else` after a failed block is still part of the same `if`
    let r = parse_statement("if (a) { x +; } else { y; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let r = parse_statement("if (a) { x; } else { y +; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    // both blocks are reported, each once
    let r = parse_statement("if (a) { x +; } else { y +; }");
    let codes: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(codes, ["E0201", "E0201"]);
}

#[test]
fn recovery_keeps_the_block_boundary() {
    // the error is at the `}` itself: the block must still close
    let r = parse_statement("{ x = }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let r = parse_statement("{ int x = }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    // braces inside the skipped region are balanced
    let r = parse_statement("{ return (x) { a; { b; } } ok; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
}

#[test]
fn block_items_sequence() {
    let r = parse_block_items("int a = 1; a++; { int b; } if (a) a = 2;");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let dumps: Vec<String> = r.value.unwrap().iter().map(dump_item).collect();
    assert_eq!(
        dumps,
        [
            "(decl [int] a = (int 1))",
            "(expr (post++ (id a)))",
            "(block (decl [int] b))",
            "(if (id a) (expr (= (id a) (int 2))))"
        ]
    );
    assert_eq!(parse_block_items("").value.unwrap().len(), 0);
}

#[test]
fn block_items_recover_and_terminate() {
    let r = parse_block_items("int a; int = 1; b +; int c; *p; d;");
    assert!(r.value.is_none());
    let codes: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(codes, ["E0201", "E0201", "E0202"]);
    for src in [
        "}", "}}}", "{", "{ x", ";;;", "int", "if", "x }", "} x;", "@",
    ] {
        let r = parse_block_items(src);
        assert_eq!(r.value.is_some(), r.diagnostics.is_empty(), "{src:?}");
    }
}

#[test]
fn incremental_api() {
    let mut p = Parser::new("int a; b; }");
    assert!(matches!(p.parse_block_item(), Some(BlockItem::Decl(_))));
    assert!(matches!(p.parse_block_item(), Some(BlockItem::Stmt(_))));
    assert!(p.parse_block_item().is_none());
    p.recover_in_block(); // stops before `}`
    assert!(!p.at_eof());
    let mut p = Parser::new("{ x; } y");
    let b = p.parse_compound_statement().unwrap();
    assert_eq!(b.items.len(), 1);
    assert!(p.parse_statement().is_none()); // `y` without `;`
}

#[test]
fn deep_nesting_and_long_blocks() {
    let src = format!("{}x;{}", "{".repeat(200), "}".repeat(200));
    assert!(parse_statement(&src).is_ok());
    let src = format!("{}x;", "if (a) ".repeat(200));
    assert!(parse_statement(&src).is_ok());
    let items: String = (0..2000).map(|i| format!("v{i} = {i}; ")).collect();
    let r = parse_statement(&format!("{{ {items} }}"));
    assert!(r.is_ok(), "{:?}", r.diagnostics);
    let StmtKind::Compound(b) = r.value.unwrap().kind else {
        panic!()
    };
    assert_eq!(b.items.len(), 2000);
}

// ---- invariants over generated inputs ----------------------------------------------------

#[test]
fn seeded_random_token_sequences_never_panic_and_keep_invariants() {
    let toks = [
        "int", "const", "x", "y", "1", "=", ",", ";", "(", ")", "{", "}", "if", "else", "while",
        "do", "for", "return", "break", "continue", "switch", "goto", ":", "+", "++", "?", "@",
        "*", "struct",
    ];
    let shaped = [
        "x = 1;",
        "int a = 2;",
        "if ( x )",
        "else",
        "{",
        "}",
        ";",
        "y ++ ;",
        "{ }",
        "if ( a ) b ; else c ;",
        "a + ;",
        "while ( x ) y ;",
        "do x ; while ( y ) ;",
        "for ( i = 0 ; i < 3 ; i ++ ) { break ; }",
        "continue ;",
        "return ;",
        "return x + 1 ;",
        "f ( x , y ) ;",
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
            let n = (next() % 8) as usize + 1;
            (0..n)
                .map(|_| shaped[(next() % shaped.len() as u64) as usize])
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            let n = (next() % 14) as usize + 1;
            (0..n)
                .map(|_| toks[(next() % toks.len() as u64) as usize])
                .collect::<Vec<_>>()
                .join(" ")
        };

        let single = parse_statement(&src);
        match &single.value {
            Some(st) => {
                ok += 1;
                assert!(single.diagnostics.is_empty(), "{src:?}");
                assert!(st.span.end as usize <= src.len(), "{src:?}");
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
        let many = parse_block_items(&src);
        assert_eq!(many.value.is_some(), many.diagnostics.is_empty(), "{src:?}");
        if let Some(items) = &many.value {
            for w in items.windows(2) {
                assert!(w[0].span().end <= w[1].span().start, "{src:?}: overlap");
            }
        }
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
    assert!(
        doc.contains("| E0207 |"),
        "E0207 missing from docs/diagnostics.md"
    );
}

// ---- loops, break and continue (Sprint 00-10) ---------------------------------------------

#[test]
fn while_loops() {
    assert_eq!(s("while (x) y;"), "(while (id x) (expr (id y)))");
    assert_eq!(s("while (x) ;"), "(while (id x) (empty))");
    assert_eq!(s("while (1) {}"), "(while (int 1) (block))");
    assert_eq!(
        s("while (a, b) { a++; }"),
        "(while (comma (id a) (id b)) (block (expr (post++ (id a)))))"
    );
    assert_eq!(
        s("while (a) while (b) x;"),
        "(while (id a) (while (id b) (expr (id x))))"
    );
}

#[test]
fn do_while_loops() {
    assert_eq!(s("do x; while (y);"), "(do (expr (id x)) (id y))");
    assert_eq!(s("do ; while (0);"), "(do (empty) (int 0))");
    assert_eq!(
        s("do { x++; } while (x < 3);"),
        "(do (block (expr (post++ (id x)))) (< (id x) (int 3)))"
    );
    assert_eq!(
        s("do do x; while (a); while (b);"),
        "(do (do (expr (id x)) (id a)) (id b))"
    );
}

#[test]
fn for_loops() {
    assert_eq!(s("for (;;) x;"), "(for _ _ _ (expr (id x)))");
    assert_eq!(
        s("for (i = 0; i < 3; i++) x;"),
        "(for (= (id i) (int 0)) (< (id i) (int 3)) (post++ (id i)) (expr (id x)))"
    );
    assert_eq!(
        s("for (int i = 0; i < 3; i++) {}"),
        "(for (decl [int] i = (int 0)) (< (id i) (int 3)) (post++ (id i)) (block))"
    );
    assert_eq!(
        s("for (int i = 0, j = 1; ; ) ;"),
        "(for (decl [int] i = (int 0) j = (int 1)) _ _ (empty))"
    );
    assert_eq!(s("for (; x; ) y;"), "(for _ (id x) _ (expr (id y)))");
    assert_eq!(
        s("for (a, b; c; d, e) ;"),
        "(for (comma (id a) (id b)) (id c) (comma (id d) (id e)) (empty))"
    );
}

#[test]
fn break_and_continue() {
    assert_eq!(s("break;"), "(break)");
    assert_eq!(s("continue;"), "(continue)");
    assert_eq!(
        s("while (1) { if (x) break; else continue; }"),
        "(while (int 1) (block (if (id x) (break) (continue))))"
    );
    // placement is a semantic check: the parser accepts it anywhere
    assert_eq!(s("{ break; }"), "(block (break))");
}

#[test]
fn dangling_else_inside_loops() {
    assert_eq!(
        s("while (a) if (b) x; else y;"),
        "(while (id a) (if (id b) (expr (id x)) (expr (id y))))"
    );
    assert_eq!(
        s("if (a) while (b) x; else y;"),
        "(if (id a) (while (id b) (expr (id x))) (expr (id y)))"
    );
}

#[test]
fn loop_spans() {
    let src = "  while ( a ) { x ; }  ";
    let st = parse_statement(src).value.unwrap();
    assert_eq!(text_of(src, st.span), "while ( a ) { x ; }");

    let src = "  do  x ;  while ( a ) ;  ";
    let st = parse_statement(src).value.unwrap();
    assert_eq!(text_of(src, st.span), "do  x ;  while ( a ) ;");
    let StmtKind::DoWhile { body, cond } = &st.kind else {
        panic!("not a do-while");
    };
    assert_eq!(text_of(src, body.span), "x ;");
    assert_eq!(text_of(src, cond.span), "a");

    let src = " for ( int i = 0 ; i < 2 ; i ++ ) y ; ";
    let st = parse_statement(src).value.unwrap();
    assert_eq!(
        text_of(src, st.span),
        "for ( int i = 0 ; i < 2 ; i ++ ) y ;"
    );
    let StmtKind::For {
        init,
        cond,
        step,
        body,
    } = &st.kind
    else {
        panic!("not a for");
    };
    let yek_ast::ForInit::Decl(d) = init else {
        panic!("not a declaration");
    };
    assert_eq!(text_of(src, d.span), "int i = 0 ;");
    assert_eq!(text_of(src, cond.as_ref().unwrap().span), "i < 2");
    assert_eq!(text_of(src, step.as_ref().unwrap().span), "i ++");
    assert_eq!(text_of(src, body.span), "y ;");

    let src = " break ; ";
    assert_eq!(
        text_of(src, parse_statement(src).value.unwrap().span),
        "break ;"
    );
}

#[test]
fn loop_syntax_errors() {
    assert_eq!(msg("while x;"), "expected `(` after `while`, found `x`");
    assert_eq!(msg("while (x y;"), "expected `)`, found `y`");
    assert_eq!(codes("while () x;"), ["E0201"]);
    assert_eq!(codes("while (x)"), ["E0201"]);
    assert_eq!(codes("while (x) int y;"), ["E0201"]); // a declaration is not a statement
    assert_eq!(
        msg("do x;"),
        "expected `while` after the body of `do`, found end of input"
    );
    assert_eq!(codes("do x; while (y)"), ["E0201"]);
    assert_eq!(
        msg("do x; while (y)"),
        "expected `;` after `do ... while (...)`, found end of input"
    );
    assert_eq!(codes("do while (y);"), ["E0201"]);
    assert_eq!(msg("for;"), "expected `(` after `for`, found `;`");
    assert_eq!(msg("for (;) x;"), "expected an expression, found `)`");
    assert_eq!(codes("for (;;"), ["E0201"]);
    assert_eq!(codes("for (;; x;"), ["E0201"]);
    assert_eq!(
        msg("for (i = 0 i < 3;;) x;"),
        "expected `;` after the first `for` clause, found `i`"
    );
    assert_eq!(
        s("for (;i < 3 ;) x;"),
        "(for _ (< (id i) (int 3)) _ (expr (id x)))"
    );
    assert_eq!(codes("for (;;)"), ["E0201"]);
    assert_eq!(codes("for (int i = 0) x;"), ["E0201"]);
    assert_eq!(
        msg("break"),
        "expected `;` after `break`, found end of input"
    );
    assert_eq!(
        msg("continue x;"),
        "expected `;` after `continue`, found `x`"
    );
    // constructs of later sprints inside the clauses
    assert_eq!(codes("for (static int i = 0;;) x;"), ["E0202"]);
    assert_eq!(codes("for (int *p;;) x;"), ["E0202"]);
}

#[test]
fn loop_errors_name_the_unclosed_paren() {
    let r = parse_statement("for (;; i++ x;");
    let d = &r.diagnostics[0];
    assert_eq!(d.secondary[0].message, "unclosed `(` here");
    assert_eq!(d.secondary[0].span, Span::new(4, 5));
}

#[test]
fn loop_recovery_inside_blocks() {
    // each broken loop is reported once and the following items are still checked
    let r = parse_statement("{ while (x +) a; for (;;) b; do c; while (; d +; }");
    let codes: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(codes, ["E0201", "E0201", "E0201"], "{:?}", r.diagnostics);

    // a failed block body has resynchronised: the rest of the loop is not reported again
    let r = parse_statement("{ while (a) { x +; } y; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let r = parse_statement("{ do { x +; } while (a); y; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let r = parse_statement("{ for (;;) { x +; } y; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let r = parse_statement("{ if (a) while (b) { x +; } else y; }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);

    let r = parse_block_items("while (a) b; *p; for (;;) c; break;");
    assert!(r.value.is_none());
    let codes: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(codes, ["E0202"]);
}

#[test]
fn loops_as_block_items() {
    let r = parse_block_items("int i; for (i = 0; i < 3; i++) { continue; } while (i) i--;");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.value.unwrap().len(), 3);
}

#[test]
fn deep_loop_nesting() {
    let src = format!("{}x;", "while (a) ".repeat(200));
    assert!(parse_statement(&src).is_ok());
    let src = format!("{}x;", "for (;;) ".repeat(200));
    assert!(parse_statement(&src).is_ok());
    let src = format!("{}x;{}", "do ".repeat(200), " while (a);".repeat(200));
    assert!(parse_statement(&src).is_ok());
}

// ---- return and calls in statements (Sprint 00-11) -----------------------------------------

#[test]
fn return_statements() {
    assert_eq!(s("return;"), "(return)");
    assert_eq!(s("return 0;"), "(return (int 0))");
    assert_eq!(s("return a, b;"), "(return (comma (id a) (id b)))");
    assert_eq!(
        s("return f(a + 1, b);"),
        "(return (call (id f) (+ (id a) (int 1)) (id b)))"
    );
    assert_eq!(
        s("if (x) return 1; else return;"),
        "(if (id x) (return (int 1)) (return))"
    );
    assert_eq!(s("while (x) return;"), "(while (id x) (return))");
    assert_eq!(s("{ return; }"), "(block (return))");
}

#[test]
fn return_spans_include_the_semicolon() {
    let st = parse_statement("  return 1 ;").value.unwrap();
    assert_eq!((st.span.start, st.span.end), (2, 12));
    let st = parse_statement("return;").value.unwrap();
    assert_eq!((st.span.start, st.span.end), (0, 7));
}

#[test]
fn return_errors() {
    assert_eq!(msg("return"), "expected an expression, found end of input");
    assert_eq!(
        msg("return 1"),
        "expected `;` after `return`, found end of input"
    );
    assert_eq!(msg("return 1 2;"), "expected `;` after `return`, found `2`");
    assert_eq!(codes("return +;"), ["E0201"]);
    assert_eq!(codes("return a = ;"), ["E0201"]);
}

#[test]
fn return_recovery_in_blocks() {
    let r = parse_statement("{ return +; return 1 2; ok; return; }");
    let c: Vec<_> = r.diagnostics.iter().map(|d| d.code.unwrap()).collect();
    assert_eq!(c, ["E0201", "E0201"]);
}

#[test]
fn calls_as_statements() {
    assert_eq!(s("f();"), "(expr (call (id f)))");
    assert_eq!(s("f(1)(2);"), "(expr (call (call (id f) (int 1)) (int 2)))");
    assert_eq!(s("x = f(y);"), "(expr (= (id x) (call (id f) (id y))))");
}

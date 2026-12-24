//! Expression parser tests (Sprint 00-07): EXPR-01 .. EXPR-08, errors and invariants.

use yek_ast::dump::dump_expr;
use yek_ast::{Expr, ExprKind};
use yek_parser::{parse_assignment_expression, parse_expression};

/// Parses and dumps; panics with diagnostics if parsing failed.
fn d(src: &str) -> String {
    let r = parse_expression(src);
    assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    dump_expr(
        r.value
            .as_ref()
            .unwrap_or_else(|| panic!("{src:?}: no value")),
    )
}

/// First diagnostic's (code, message) for an input that must fail.
fn err(src: &str) -> (&'static str, String) {
    let r = parse_expression(src);
    assert!(r.value.is_none(), "{src:?} should fail");
    let first = r
        .diagnostics
        .first()
        .unwrap_or_else(|| panic!("{src:?}: no diagnostic"));
    (first.code.unwrap(), first.message.clone())
}

#[test]
fn primary_expressions() {
    assert_eq!(d("x"), "(id x)");
    assert_eq!(d("42"), "(int 42)");
    assert_eq!(d("0x2Au"), "(int 42u)");
    assert_eq!(d("017L"), "(int 15l)");
    assert_eq!(d("'a'"), "(char 97)");
    assert_eq!(d("'\\n'"), "(char 10)");
    assert_eq!(d("\"hi\""), "(str \"hi\")");
    assert_eq!(d("(x)"), "(paren (id x))");
    assert_eq!(d("((1))"), "(paren (paren (int 1)))");
}

#[test]
fn unary_operators() {
    assert_eq!(d("-x"), "(u- (id x))");
    assert_eq!(d("+x"), "(u+ (id x))");
    assert_eq!(d("!x"), "(! (id x))");
    assert_eq!(d("~x"), "(~ (id x))");
    assert_eq!(d("- - x"), "(u- (u- (id x)))");
    assert_eq!(d("!~-x"), "(! (~ (u- (id x))))");
}

#[test]
fn increment_and_decrement() {
    assert_eq!(d("++x"), "(pre++ (id x))");
    assert_eq!(d("--x"), "(pre-- (id x))");
    assert_eq!(d("x++"), "(post++ (id x))");
    assert_eq!(d("x--"), "(post-- (id x))");
    assert_eq!(d("x++ ++"), "(post++ (post++ (id x)))"); // syntactically fine; sema rejects it
    assert_eq!(d("++x++"), "(pre++ (post++ (id x)))"); // postfix binds tighter
    assert_eq!(d("-x++"), "(u- (post++ (id x)))");
    // maximal munch: a+++b is (a++) + b
    assert_eq!(d("a+++b"), "(+ (post++ (id a)) (id b))");
    assert_eq!(d("a- --b"), "(- (id a) (pre-- (id b)))");
}

#[test]
fn binary_precedence_follows_the_table() {
    assert_eq!(d("1+2*3"), "(+ (int 1) (* (int 2) (int 3)))");
    assert_eq!(d("1*2+3"), "(+ (* (int 1) (int 2)) (int 3))");
    assert_eq!(d("a<<1+2"), "(<< (id a) (+ (int 1) (int 2)))");
    assert_eq!(d("a<b<<1"), "(< (id a) (<< (id b) (int 1)))");
    assert_eq!(d("a==b<c"), "(== (id a) (< (id b) (id c)))");
    assert_eq!(d("a&b==c"), "(& (id a) (== (id b) (id c)))");
    assert_eq!(d("a^b&c"), "(^ (id a) (& (id b) (id c)))");
    assert_eq!(d("a|b^c"), "(| (id a) (^ (id b) (id c)))");
    assert_eq!(d("a&&b|c"), "(&& (id a) (| (id b) (id c)))");
    assert_eq!(d("a||b&&c"), "(|| (id a) (&& (id b) (id c)))");
    assert_eq!(d("-a*b"), "(* (u- (id a)) (id b))");
}

#[test]
fn every_binary_operator_parses() {
    for op in [
        "*", "/", "%", "+", "-", "<<", ">>", "<", ">", "<=", ">=", "==", "!=", "&", "^", "|", "&&",
        "||",
    ] {
        assert_eq!(d(&format!("a {op} b")), format!("({op} (id a) (id b))"));
    }
}

#[test]
fn binary_operators_are_left_associative() {
    assert_eq!(d("a-b-c"), "(- (- (id a) (id b)) (id c))");
    assert_eq!(d("a/b*c"), "(* (/ (id a) (id b)) (id c))");
    assert_eq!(d("a%b%c"), "(% (% (id a) (id b)) (id c))");
    assert_eq!(d("a<<b>>c"), "(>> (<< (id a) (id b)) (id c))");
    assert_eq!(d("a||b||c"), "(|| (|| (id a) (id b)) (id c))");
    assert_eq!(d("a<b<c"), "(< (< (id a) (id b)) (id c))");
}

#[test]
fn parentheses_override_precedence() {
    assert_eq!(d("(1+2)*3"), "(* (paren (+ (int 1) (int 2))) (int 3))");
}

#[test]
fn assignment_is_right_associative() {
    assert_eq!(d("a=b=c"), "(= (id a) (= (id b) (id c)))");
    assert_eq!(d("a=b+c"), "(= (id a) (+ (id b) (id c)))");
    assert_eq!(d("a+=b-=c"), "(+= (id a) (-= (id b) (id c)))");
    for op in [
        "=", "*=", "/=", "%=", "+=", "-=", "<<=", ">>=", "&=", "^=", "|=",
    ] {
        assert_eq!(d(&format!("a {op} 1")), format!("({op} (id a) (int 1))"));
    }
}

#[test]
fn assignment_lhs_is_a_unary_expression() {
    assert_eq!(d("++a = 1"), "(= (pre++ (id a)) (int 1))");
    assert_eq!(d("(a) = 1"), "(= (paren (id a)) (int 1))");
    assert_eq!(d("1 = 2"), "(= (int 1) (int 2))"); // syntactic only; sema rejects it
    for bad in ["a+b=c", "a?b:c=d", "a,b=c=d", "a&&b=1", "(a,b)=1"] {
        let r = parse_expression(bad);
        if bad == "a,b=c=d" {
            assert!(r.is_ok(), "{bad}: comma then assignment is valid");
            continue;
        }
        if bad == "(a,b)=1" {
            assert!(r.is_ok(), "{bad}: parenthesised lhs is syntactically unary");
            continue;
        }
        assert!(r.value.is_none(), "{bad}");
        assert_eq!(r.diagnostics[0].code, Some("E0203"), "{bad}");
    }
}

#[test]
fn conditional_expression() {
    assert_eq!(d("a?b:c"), "(?: (id a) (id b) (id c))");
    // right associative
    assert_eq!(
        d("a?b:c?d:e"),
        "(?: (id a) (id b) (?: (id c) (id d) (id e)))"
    );
    assert_eq!(
        d("a?b?c:d:e"),
        "(?: (id a) (?: (id b) (id c) (id d)) (id e))"
    );
    // the middle operand is a full expression (comma allowed)
    assert_eq!(d("a?b,c:d"), "(?: (id a) (comma (id b) (id c)) (id d))");
    // binds looser than ||, tighter than =
    assert_eq!(d("a||b?c:d"), "(?: (|| (id a) (id b)) (id c) (id d))");
    assert_eq!(d("x=a?b:c"), "(= (id x) (?: (id a) (id b) (id c)))");
    // assignment inside the middle operand
    assert_eq!(d("a?x=1:2"), "(?: (id a) (= (id x) (int 1)) (int 2))");
}

#[test]
fn comma_expression() {
    assert_eq!(d("a,b"), "(comma (id a) (id b))");
    assert_eq!(d("a,b,c"), "(comma (id a) (id b) (id c))");
    assert_eq!(
        d("a=1,b=2"),
        "(comma (= (id a) (int 1)) (= (id b) (int 2)))"
    );
    assert_eq!(d("(a,b)"), "(paren (comma (id a) (id b)))");
}

#[test]
fn assignment_entry_point_stops_at_comma() {
    let r = parse_assignment_expression("a, b");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics[0].code, Some("E0201"));
    let ok = parse_assignment_expression("a = b");
    assert!(ok.is_ok());
}

#[test]
fn spans_cover_the_whole_node() {
    let src = " a + b * 2 ";
    let e = parse_expression(src).value.unwrap();
    assert_eq!(e.span.slice(src), Some("a + b * 2"));
    let ExprKind::Binary { rhs, .. } = &e.kind else {
        panic!()
    };
    assert_eq!(rhs.span.slice(src), Some("b * 2"));

    let src = "(x)++";
    let e = parse_expression(src).value.unwrap();
    assert_eq!(e.span.slice(src), Some("(x)++"));

    let src = "-  y";
    assert_eq!(
        parse_expression(src).value.unwrap().span.slice(src),
        Some("-  y")
    );

    let src = "c ? 1 : 2";
    assert_eq!(
        parse_expression(src).value.unwrap().span.slice(src),
        Some(src)
    );

    let src = "a , b";
    assert_eq!(
        parse_expression(src).value.unwrap().span.slice(src),
        Some(src)
    );
}

#[test]
fn comments_and_whitespace_are_ignored() {
    assert_eq!(d("1 /* c */ + // line\n 2"), "(+ (int 1) (int 2))");
    assert_eq!(d("1 +\\\n2"), "(+ (int 1) (int 2))");
}

// ---- errors ----------------------------------------------------------------------------

#[test]
fn empty_input_is_an_error() {
    let (code, msg) = err("");
    assert_eq!(code, "E0201");
    assert_eq!(msg, "expected an expression, found end of input");
    assert_eq!(err("   ").0, "E0201");
}

#[test]
fn missing_operands() {
    assert_eq!(err("1 +").1, "expected an expression, found end of input");
    assert_eq!(err("* 2").0, "E0202"); // `*` is deref, not yet supported
    assert_eq!(err("1 + * 2").0, "E0202");
    assert_eq!(err("a = ").0, "E0201");
    assert_eq!(err(", a").0, "E0201");
    assert_eq!(err("a, ").0, "E0201");
    assert_eq!(
        err("a ? b").1,
        "expected `:` of the conditional expression, found end of input"
    );
    assert_eq!(err("a ? : c").0, "E0201");
    assert_eq!(err("a ? b :").0, "E0201");
}

#[test]
fn unbalanced_parentheses() {
    let r = parse_expression("(1 + 2");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics[0].message, "expected `)`, found end of input");
    assert_eq!(
        r.diagnostics[0].secondary.len(),
        1,
        "points at the open paren"
    );
    assert_eq!(err("1 + 2)").1, "expected end of expression, found `)`");
    assert_eq!(err("()").0, "E0201");
}

#[test]
fn trailing_tokens_are_rejected() {
    assert_eq!(err("a b").1, "expected end of expression, found `b`");
    assert_eq!(err("1 2").0, "E0201");
    assert_eq!(err("a ;").1, "expected end of expression, found `;`");
}

#[test]
fn keywords_are_not_expressions() {
    assert_eq!(err("return").1, "expected an expression, found `return`");
    assert_eq!(err("a + while").0, "E0201");
}

#[test]
fn later_sprint_constructs_say_so() {
    for (src, id) in [
        ("a[1]", "EXPR-12"),
        ("a.b", "EXPR-13"),
        ("a->b", "EXPR-13"),
        ("&a", "EXPR-12"),
        ("*p", "EXPR-12"),
        ("(int *)p", "TYPE-06"),
        ("sizeof(char[3])", "TYPE-07"),
        ("(struct s *)p", "TYPE-08"),
        ("sizeof(enum e)", "TYPE-09"),
        ("\"a\" \"b\"", "LEX-06"),
    ] {
        let (code, msg) = err(src);
        assert_eq!(code, "E0202", "{src}");
        assert!(msg.contains(id), "{src}: {msg}");
        assert!(msg.contains("docs/c-subset.md"), "{src}: {msg}");
    }
    let (_, msg) = err("a[1]");
    assert_eq!(
        msg,
        "the subscript operator `[]` is not supported by the parser yet (see docs/c-subset.md, EXPR-12; planned for Sprint 00-28)"
    );
}

#[test]
fn lexical_errors_are_reported_once_and_first() {
    let r = parse_expression("1 + @");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, Some("E0101"));

    let r = parse_expression("08 + 1");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, Some("E0113"));

    let r = parse_expression("1.5");
    assert!(r.value.is_none());
    assert_eq!(r.diagnostics[0].code, Some("E0102"));
}

#[test]
fn deep_nesting_does_not_overflow() {
    let n = 200;
    let src = format!("{}1{}", "(".repeat(n), ")".repeat(n));
    assert!(parse_expression(&src).is_ok());
    let src = format!("{}x", "-".repeat(n));
    assert!(parse_expression(&src).is_ok());
    let src = (0..n).map(|_| "a").collect::<Vec<_>>().join("+");
    assert!(parse_expression(&src).is_ok());
}

// ---- invariants over generated inputs ----------------------------------------------------

/// Checks that spans nest: every child is inside its parent and the node is inside the source.
fn check_spans(e: &Expr, parent: Option<yek_ast::Span>, len: u32) {
    assert!(e.span.start <= e.span.end && e.span.end <= len);
    if let Some(p) = parent {
        assert!(
            p.start <= e.span.start && e.span.end <= p.end,
            "{e:?} not inside {p:?}"
        );
    }
    let kids: Vec<&Expr> = match &e.kind {
        ExprKind::Paren(x) | ExprKind::SizeofExpr(x) => vec![x],
        ExprKind::Unary { operand, .. } | ExprKind::Cast { operand, .. } => vec![operand],
        ExprKind::Binary { lhs, rhs, .. } | ExprKind::Assign { lhs, rhs, .. } => vec![lhs, rhs],
        ExprKind::Conditional {
            cond,
            then,
            otherwise,
        } => vec![cond, then, otherwise],
        ExprKind::Comma(v) => v.iter().collect(),
        _ => vec![],
    };
    for k in kids {
        check_spans(k, Some(e.span), len);
    }
}

#[test]
fn seeded_random_token_sequences_never_panic_and_keep_invariants() {
    let toks = [
        "a", "b", "1", "0x1F", "'c'", "\"s\"", "(", ")", "+", "-", "*", "/", "%", "<<", ">>", "<",
        ">", "<=", ">=", "==", "!=", "&", "^", "|", "&&", "||", "!", "~", "++", "--", "?", ":",
        ",", "=", "+=", "<<=", "[", "]", ".", "->", ";", "sizeof", "int", "@",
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
        let n = (next() % 12) as usize + 1;
        let src = (0..n)
            .map(|_| toks[(next() % toks.len() as u64) as usize])
            .collect::<Vec<_>>()
            .join(" ");
        let r = parse_expression(&src);
        match &r.value {
            Some(e) => {
                ok += 1;
                assert!(r.diagnostics.is_empty(), "{src:?}");
                check_spans(e, None, src.len() as u32);
            }
            None => {
                failed += 1;
                assert!(
                    !r.diagnostics.is_empty(),
                    "{src:?}: failed without a diagnostic"
                );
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
    for code in ["E0201", "E0202", "E0203", "E0204"] {
        assert!(
            doc.contains(&format!("| {code} |")),
            "{code} missing from docs/diagnostics.md"
        );
    }
}

// ---- function calls (Sprint 00-11, EXPR-09) -------------------------------------------------

#[test]
fn function_calls() {
    assert_eq!(d("f()"), "(call (id f))");
    assert_eq!(d("f(1)"), "(call (id f) (int 1))");
    assert_eq!(
        d("f(1, a + 2, g(3))"),
        "(call (id f) (int 1) (+ (id a) (int 2)) (call (id g) (int 3)))"
    );
    // a comma between arguments separates them; a parenthesised comma is the operator
    assert_eq!(
        d("f((a, b))"),
        "(call (id f) (paren (comma (id a) (id b))))"
    );
    // calls chain and bind tighter than unary and binary operators
    assert_eq!(d("f(1)(2)"), "(call (call (id f) (int 1)) (int 2))");
    assert_eq!(
        d("-f(1) + g()"),
        "(+ (u- (call (id f) (int 1))) (call (id g)))"
    );
    assert_eq!(d("f(1)++"), "(post++ (call (id f) (int 1)))");
    assert_eq!(d("(f)(1)"), "(call (paren (id f)) (int 1))");
    // an argument is an assignment_expr
    assert_eq!(
        d("f(a = 1, b ? c : d)"),
        "(call (id f) (= (id a) (int 1)) (?: (id b) (id c) (id d)))"
    );
    // a call can be assigned to (sema rejects it: not an lvalue)
    assert_eq!(d("f() = 1"), "(= (call (id f)) (int 1))");
}

#[test]
fn call_spans() {
    let src = "  f( 1 , 2 ) ";
    let e = parse_expression(src).value.unwrap();
    assert_eq!((e.span.start, e.span.end), (2, 12));
    if let ExprKind::Call { callee, args } = &e.kind {
        assert_eq!((callee.span.start, callee.span.end), (2, 3));
        assert_eq!(args.len(), 2);
        assert_eq!((args[1].span.start, args[1].span.end), (9, 10));
    } else {
        panic!("not a call: {e:?}");
    }
}

#[test]
fn call_errors() {
    assert_eq!(err("f(").1, "expected an expression, found end of input");
    assert_eq!(
        err("f(1").1,
        "expected `,` or `)` in the argument list, found end of input"
    );
    assert_eq!(
        err("f(1 2)").1,
        "expected `,` or `)` in the argument list, found `2`"
    );
    assert_eq!(err("f(1,)").1, "expected an expression, found `)`");
    assert_eq!(err("f(,1)").1, "expected an expression, found `,`");
    // the unclosed parenthesis is pointed at
    let r = parse_expression("f(1");
    assert_eq!(r.diagnostics[0].secondary.len(), 1);
    assert_eq!(r.diagnostics[0].secondary[0].message, "unclosed `(` here");
    // an error inside an argument is reported once
    assert_eq!(parse_expression("f(1 +, 2)").diagnostics.len(), 1);
}

#[test]
fn deeply_nested_calls() {
    let n = 200;
    let src = format!("{}x{}", "f(".repeat(n), ")".repeat(n));
    assert!(parse_expression(&src).is_ok());
    let src = format!("f{}", "()".repeat(500));
    assert!(parse_expression(&src).is_ok());
}

// ---- casts and sizeof (Sprint 00-15) ------------------------------------------------------------

#[test]
fn casts_and_sizeof() {
    let dump = |src: &str| {
        let r = parse_expression(src);
        assert!(r.is_ok(), "{src}: {:?}", r.diagnostics);
        yek_ast::dump::dump_expr(&r.value.unwrap())
    };
    // a cast binds tighter than any binary operator and nests to the right
    for (src, want) in [
        ("(int)a + b", "(+ (cast [int] (id a)) (id b))"),
        ("(int)(char)a", "(cast [int] (cast [char] (id a)))"),
        ("-(int)a", "(u- (cast [int] (id a)))"),
        ("(int)-a", "(cast [int] (u- (id a)))"),
        ("sizeof a", "(sizeof (id a))"),
        ("sizeof(int)", "(sizeof-type [int])"),
        ("sizeof sizeof a", "(sizeof (sizeof (id a)))"),
        ("sizeof(int) * 2", "(* (sizeof-type [int]) (int 2))"),
        ("sizeof a * 2", "(* (sizeof (id a)) (int 2))"),
    ] {
        assert_eq!(dump(src), want, "{src}");
    }
    // `sizeof (x)` is an expression, and the postfix operators belong to its operand
    let e = parse_expression("sizeof(a)++").value.unwrap();
    let ExprKind::SizeofExpr(inner) = &e.kind else {
        panic!("{e:?}")
    };
    assert!(matches!(inner.kind, ExprKind::Unary { .. }));
}

#[test]
fn cast_and_sizeof_spans() {
    let src = " (char) x + sizeof ( int ) ";
    let e = parse_expression(src).value.unwrap();
    let ExprKind::Binary { lhs, rhs, .. } = &e.kind else {
        panic!("{e:?}")
    };
    assert_eq!(lhs.span.slice(src), Some("(char) x"));
    assert_eq!(rhs.span.slice(src), Some("sizeof ( int )"));
    let ExprKind::SizeofType(t) = &rhs.kind else {
        panic!("{rhs:?}")
    };
    assert_eq!(t.span.slice(src), Some("int"));
}

#[test]
fn cast_and_sizeof_errors() {
    for (src, code, part) in [
        ("(int x", "E0201", "`)` after the type name"),
        ("(int)", "E0201", "expected an expression"),
        ("sizeof", "E0201", "expected an expression"),
        ("sizeof(int", "E0201", "`)` after the type name"),
        // `sizeof (int)` is complete, so a cast operand cannot follow
        ("sizeof(int)a", "E0201", "expected end of expression"),
        // the operand of `++` is a unary expression, not a cast
        ("++(int)a", "E0201", "found `int`"),
        // a cast is not a unary expression, so it is never the left side of `=`
        ("(int)a = 1", "E0203", "left-hand side"),
        ("(const)a", "E0206", "no type specifier"),
        ("(float)a", "E0205", "TYPE-11"),
        ("sizeof(volatile int)", "E0205", "TYPE-16"),
        ("(int){1}", "E0208", "DECL-10"),
        ("sizeof(int){1}", "E0208", "DECL-10"),
    ] {
        let (got, msg) = err(src);
        assert_eq!(got, code, "{src}: {msg}");
        assert!(msg.contains(part), "{src}: {msg}");
    }
}

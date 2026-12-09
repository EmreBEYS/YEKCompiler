//! Lexer behaviour tests (Sprint 00-04): LEX-01 .. LEX-05, error recovery, invariants.

use yek_lexer::literal::{decode_char, decode_int, decode_string};
use yek_lexer::{lex, Keyword, LexErrorKind, Lexed, Punct, TokenKind};

/// Token kinds without Eof; asserts there were no lexical errors.
fn kinds(src: &str) -> Vec<TokenKind> {
    let l = lex(src);
    assert!(l.errors.is_empty(), "{src:?}: {:?}", l.errors);
    l.tokens
        .iter()
        .map(|t| t.kind)
        .filter(|k| *k != TokenKind::Eof)
        .collect()
}

fn texts<'a>(src: &'a str, l: &Lexed) -> Vec<&'a str> {
    l.tokens
        .iter()
        .filter(|t| t.kind != TokenKind::Eof)
        .map(|t| t.text(src).unwrap())
        .collect()
}

fn first_error(src: &str) -> LexErrorKind {
    let l = lex(src);
    assert!(!l.errors.is_empty(), "{src:?} should have failed");
    l.errors[0].kind
}

use Keyword as K;
use Punct as P;
use TokenKind::{CharConst, Ident, IntConst, Keyword as Kw, Punct as Pu, StringLiteral};

#[test]
fn empty_and_whitespace_only_give_just_eof() {
    for src in [
        "",
        " ",
        "\n\t\r\n \x0b\x0c",
        "// c",
        "/* c */",
        "/**/\n//\n",
    ] {
        let l = lex(src);
        assert!(l.errors.is_empty());
        assert_eq!(l.tokens.len(), 1, "{src:?}");
        assert_eq!(l.tokens[0].kind, TokenKind::Eof);
        assert_eq!(l.tokens[0].span.start as usize, src.len());
        assert!(l.tokens[0].span.is_empty());
    }
}

#[test]
fn small_function() {
    let src = "int main(void) { return 0; }";
    assert_eq!(
        kinds(src),
        vec![
            Kw(K::Int),
            Ident,
            Pu(P::LParen),
            Kw(K::Void),
            Pu(P::RParen),
            Pu(P::LBrace),
            Kw(K::Return),
            IntConst,
            Pu(P::Semi),
            Pu(P::RBrace),
        ]
    );
    let l = lex(src);
    assert_eq!(
        texts(src, &l),
        ["int", "main", "(", "void", ")", "{", "return", "0", ";", "}"]
    );
}

#[test]
fn identifiers_vs_keywords() {
    assert_eq!(
        kinds("_x x1 whilex While _Bool"),
        vec![Ident, Ident, Ident, Ident, Kw(K::Bool)]
    );
    // Unsupported keywords are still keyword tokens (the parser reports "unsupported").
    assert_eq!(kinds("goto double"), vec![Kw(K::Goto), Kw(K::Double)]);
}

#[test]
fn every_keyword_and_punctuator_lexes_to_itself() {
    for &k in Keyword::ALL {
        assert_eq!(kinds(k.as_str()), vec![Kw(k)], "{}", k.as_str());
    }
    for &p in Punct::ALL {
        assert_eq!(kinds(p.as_str()), vec![Pu(p)], "{}", p.as_str());
    }
}

#[test]
fn maximal_munch_in_context() {
    assert_eq!(
        kinds("a+++b"),
        vec![Ident, Pu(P::PlusPlus), Pu(P::Plus), Ident]
    );
    assert_eq!(kinds("x>>=1"), vec![Ident, Pu(P::ShrAssign), IntConst]);
    assert_eq!(kinds("a->b"), vec![Ident, Pu(P::Arrow), Ident]);
    assert_eq!(
        kinds("a- -b"),
        vec![Ident, Pu(P::Minus), Pu(P::Minus), Ident]
    );
    assert_eq!(kinds("a--b"), vec![Ident, Pu(P::MinusMinus), Ident]);
    assert_eq!(kinds("f(int,...)")[3..5], [Pu(P::Comma), Pu(P::Ellipsis)]);
    // `..` is two dots; `<:` is not a digraph (LEX-07).
    assert_eq!(kinds(".."), vec![Pu(P::Dot), Pu(P::Dot)]);
    assert_eq!(kinds("<:"), vec![Pu(P::Lt), Pu(P::Colon)]);
    assert_eq!(kinds("#define"), vec![Pu(P::Hash), Ident]);
    assert_eq!(kinds("a##b"), vec![Ident, Pu(P::HashHash), Ident]);
}

#[test]
fn integer_constants() {
    let src = "0 7 42 017 0x2A 0XfF 1u 2UL 3llu 0x1fULL";
    let l = lex(src);
    assert!(l.errors.is_empty());
    let vals: Vec<u64> = l
        .tokens
        .iter()
        .filter(|t| t.kind == IntConst)
        .map(|t| decode_int(t.text(src).unwrap()).unwrap().value)
        .collect();
    assert_eq!(vals, [0, 7, 42, 15, 42, 255, 1, 2, 3, 31]);
    // A minus sign is a separate token.
    assert_eq!(kinds("-1"), vec![Pu(P::Minus), IntConst]);
}

#[test]
fn bad_integer_constants_are_one_bad_token() {
    for (src, kind) in [
        ("08", LexErrorKind::InvalidDigit('8')),
        ("0x", LexErrorKind::MissingHexDigits),
        ("123abc", LexErrorKind::InvalidIntSuffix),
        ("1lL", LexErrorKind::InvalidIntSuffix),
        ("0b101", LexErrorKind::InvalidIntSuffix),
        ("99999999999999999999", LexErrorKind::IntegerOverflow),
    ] {
        let l = lex(src);
        assert_eq!(l.errors.len(), 1, "{src}");
        assert_eq!(l.errors[0].kind, kind, "{src}");
        assert_eq!(l.tokens.len(), 2, "{src}: one token + Eof");
        assert_eq!(l.tokens[0].kind, IntConst);
        assert_eq!(l.errors[0].span, l.tokens[0].span);
    }
}

#[test]
fn floating_constants_are_unsupported_not_split() {
    for src in ["1.5", ".5", "1.", "1e5", "1E+5", "0x1p3", "1.5f", "3.0e-2"] {
        let l = lex(src);
        assert_eq!(l.tokens.len(), 2, "{src}: must be one token + Eof");
        assert_eq!(l.tokens[0].kind, TokenKind::Error, "{src}");
        assert!(
            matches!(
                l.errors[0].kind,
                LexErrorKind::Unsupported {
                    feature: "LEX-09",
                    ..
                }
            ),
            "{src}"
        );
    }
    // Hex digits e/E are not exponents.
    assert_eq!(kinds("0x1e5"), vec![IntConst]);
    // Member access on an identifier is not a number.
    assert_eq!(kinds("s.x"), vec![Ident, Pu(P::Dot), Ident]);
}

#[test]
fn char_constants() {
    let src = r"'a' '\n' '\0' '\x41' '\101' '\'' '\\' '\xff'";
    let l = lex(src);
    assert!(l.errors.is_empty(), "{:?}", l.errors);
    let vals: Vec<i32> = l
        .tokens
        .iter()
        .filter(|t| t.kind == CharConst)
        .map(|t| decode_char(t.text(src).unwrap()).unwrap())
        .collect();
    assert_eq!(vals, [97, 10, 0, 65, 65, 39, 92, -1]);
}

#[test]
fn string_literals() {
    let src =
        r#""" "hello" "a\tb\n" "quote: \" done" "\x41\102\0" "// not a comment" "/* nor this */""#;
    let l = lex(src);
    assert!(l.errors.is_empty(), "{:?}", l.errors);
    let vals: Vec<Vec<u8>> = l
        .tokens
        .iter()
        .filter(|t| t.kind == StringLiteral)
        .map(|t| decode_string(t.text(src).unwrap()).unwrap())
        .collect();
    assert_eq!(vals.len(), 7);
    assert_eq!(vals[0], b"");
    assert_eq!(vals[1], b"hello");
    assert_eq!(vals[2], b"a\tb\n");
    assert_eq!(vals[3], b"quote: \" done");
    assert_eq!(vals[4], [0x41, 0x42, 0]);
    assert_eq!(vals[5], b"// not a comment");
    assert_eq!(vals[6], b"/* nor this */");
    // Adjacent literals stay separate tokens; concatenation is LEX-06 (later sprint).
    assert_eq!(kinds(r#""a" "b""#), vec![StringLiteral, StringLiteral]);
    // UTF-8 passes through string literals.
    assert_eq!(kinds("\"héllo\""), vec![StringLiteral]);
}

#[test]
fn quote_characters_inside_the_other_literal_kind() {
    assert_eq!(kinds(r#"'"' "'""#), vec![CharConst, StringLiteral]);
}

#[test]
fn comments_are_skipped_and_separate_tokens() {
    assert_eq!(kinds("a/**/b"), vec![Ident, Ident]);
    assert_eq!(kinds("a//x\nb"), vec![Ident, Ident]);
    assert_eq!(kinds("a /* multi\nline */ b"), vec![Ident, Ident]);
    assert_eq!(kinds("1 / 2"), vec![IntConst, Pu(P::Slash), IntConst]);
    assert_eq!(kinds("a /= b"), vec![Ident, Pu(P::SlashAssign), Ident]);
    // `/* */` does not nest, and `*` / `/` inside are fine.
    assert_eq!(
        kinds("/* /* */ x */"),
        vec![Ident, Pu(P::Star), Pu(P::Slash)]
    );
    assert_eq!(kinds("/***/x"), vec![Ident]);
    assert_eq!(kinds("//\r\nx"), vec![Ident]);
}

#[test]
fn unterminated_comment() {
    let l = lex("a /* oops");
    assert_eq!(l.errors.len(), 1);
    assert_eq!(l.errors[0].kind, LexErrorKind::UnterminatedComment);
    assert_eq!(l.errors[0].span.start, 2);
    assert_eq!(l.tokens.len(), 2); // `a`, Eof
}

#[test]
fn line_splicing() {
    // A splice inside an identifier, a number, a punctuator and a keyword.
    for (src, expect) in [
        ("ab\\\ncd", vec![Ident]),
        ("12\\\n34", vec![IntConst]),
        ("+\\\n+", vec![Pu(P::PlusPlus)]),
        ("re\\\nturn", vec![Kw(K::Return)]),
        ("ab\\\r\ncd", vec![Ident]),
        (">\\\n>\\\n=", vec![Pu(P::ShrAssign)]),
        ("\"ab\\\ncd\"", vec![StringLiteral]),
        ("// line \\\n still a comment\nx", vec![Ident]),
        ("/\\\n/ comment\nx", vec![Ident]),
        ("/\\\n* c *\\\n/ x", vec![Ident]),
    ] {
        assert_eq!(kinds(src), expect, "{src:?}");
    }
    // The spliced keyword really is the keyword, and the span covers the splice.
    let src = "re\\\nturn";
    let l = lex(src);
    assert_eq!(l.tokens[0].span.start, 0);
    assert_eq!(l.tokens[0].span.end as usize, src.len());
    // Splice at end of file and between tokens acts as nothing.
    assert_eq!(kinds("a \\\n"), vec![Ident]);
    assert_eq!(kinds("a\\\n b"), vec![Ident, Ident]);
    // A backslash not followed by a newline is invalid.
    assert_eq!(first_error("a \\ b"), LexErrorKind::InvalidCharacter('\\'));
}

#[test]
fn spliced_literal_values_decode() {
    let src = "12\\\n34 \"ab\\\ncd\"";
    let l = lex(src);
    assert_eq!(
        decode_int(l.tokens[0].text(src).unwrap()).unwrap().value,
        1234
    );
    assert_eq!(
        decode_string(l.tokens[1].text(src).unwrap()).unwrap(),
        b"abcd"
    );
}

#[test]
fn unterminated_literals() {
    assert_eq!(first_error("\"abc"), LexErrorKind::UnterminatedString);
    assert_eq!(
        first_error("\"abc\nint x;"),
        LexErrorKind::UnterminatedString
    );
    assert_eq!(first_error("'a"), LexErrorKind::UnterminatedChar);
    assert_eq!(first_error("'"), LexErrorKind::UnterminatedChar);
    assert_eq!(first_error("\"abc\\"), LexErrorKind::UnterminatedString);
    // Recovery: the rest of the next line still lexes.
    let l = lex("\"abc\nint x;");
    let k: Vec<_> = l.tokens.iter().map(|t| t.kind).collect();
    assert_eq!(
        k,
        vec![
            StringLiteral,
            Kw(K::Int),
            Ident,
            Pu(P::Semi),
            TokenKind::Eof
        ]
    );
}

#[test]
fn bad_literals_report_precise_errors() {
    assert_eq!(first_error("''"), LexErrorKind::EmptyCharConst);
    assert_eq!(first_error("'ab'"), LexErrorKind::MultiCharConst);
    assert_eq!(first_error(r"'\q'"), LexErrorKind::InvalidEscape('q'));
    assert_eq!(first_error(r#""\q""#), LexErrorKind::InvalidEscape('q'));
    assert_eq!(first_error(r#""\400""#), LexErrorKind::EscapeOutOfRange);
    assert_eq!(first_error(r#""\x""#), LexErrorKind::HexEscapeWithoutDigits);
}

#[test]
fn unsupported_prefixes_and_characters() {
    for src in ["L'a'", "L\"w\"", "u\"x\"", "U'x'", "u8\"x\""] {
        let l = lex(src);
        assert_eq!(l.tokens.len(), 2, "{src}: one token + Eof");
        assert_eq!(l.tokens[0].kind, TokenKind::Error, "{src}");
        let last = l.errors.last().unwrap();
        assert!(
            matches!(
                last.kind,
                LexErrorKind::Unsupported {
                    feature: "LEX-08",
                    ..
                }
            ),
            "{src}: {last:?}"
        );
    }
    // Identifiers that merely start with those letters are untouched.
    assert_eq!(kinds("L u U u8 u9"), vec![Ident; 5]);
    assert_eq!(kinds("L 'a'"), vec![Ident, CharConst]);

    assert_eq!(first_error("@"), LexErrorKind::InvalidCharacter('@'));
    assert_eq!(first_error("$"), LexErrorKind::InvalidCharacter('$'));
    assert_eq!(first_error("`"), LexErrorKind::InvalidCharacter('`'));
    assert_eq!(first_error("\x01"), LexErrorKind::InvalidCharacter('\x01'));
    assert!(matches!(
        first_error("int é;"),
        LexErrorKind::Unsupported {
            feature: "LEX-08",
            ..
        }
    ));
}

#[test]
fn errors_do_not_stop_lexing() {
    let src = "int @ x = 08 + 1;";
    let l = lex(src);
    assert_eq!(l.errors.len(), 2);
    let k: Vec<_> = l.tokens.iter().map(|t| t.kind).collect();
    assert_eq!(
        k,
        vec![
            Kw(K::Int),
            TokenKind::Error,
            Ident,
            Pu(P::Assign),
            IntConst,
            Pu(P::Plus),
            IntConst,
            Pu(P::Semi),
            TokenKind::Eof
        ]
    );
}

#[test]
fn error_messages_mention_the_feature_id() {
    let msg = first_error("1.5").to_string();
    assert!(
        msg.contains("not supported") && msg.contains("LEX-09"),
        "{msg}"
    );
}

#[test]
fn eof_is_returned_forever() {
    let mut lx = yek_lexer::Lexer::new("x");
    assert_eq!(lx.next_token().kind, Ident);
    for _ in 0..3 {
        assert_eq!(lx.next_token().kind, TokenKind::Eof);
    }
}

#[test]
fn realistic_program() {
    let src = r#"
/* Sum of 1..n */
#include <stdio.h>

static int sum(int n) {
    int total = 0;
    for (int i = 1; i <= n; ++i) {
        total += i;   // accumulate
    }
    return total;
}

int main(void) {
    char c = 'x';
    const char *s = "result: %d\n";
    unsigned long big = 0xFFFFFFFFul;
    if (sum(10) != 55 || c == '\0') return 1;
    return sum(3) >> 1 & 0x3;
}
"#;
    let l = lex(src);
    assert!(l.errors.is_empty(), "{:?}", l.errors);
    assert_eq!(l.tokens.last().unwrap().kind, TokenKind::Eof);
    let idents: Vec<_> = l
        .tokens
        .iter()
        .filter(|t| t.kind == Ident)
        .map(|t| t.text(src).unwrap())
        .collect();
    assert_eq!(
        idents,
        [
            "include", "stdio", "h", "sum", "n", "total", "i", "i", "n", "i", "total", "i",
            "total", "main", "c", "s", "big", "sum", "c", "sum"
        ]
    );
}

/// Invariants that must hold for *any* input, valid or not.
fn check_invariants(src: &str) {
    let l = lex(src);
    assert_eq!(
        l.tokens.last().map(|t| t.kind),
        Some(TokenKind::Eof),
        "{src:?}"
    );
    assert_eq!(
        l.tokens.iter().filter(|t| t.kind == TokenKind::Eof).count(),
        1,
        "{src:?}"
    );
    let mut prev_end = 0u32;
    for t in &l.tokens {
        assert!(t.span.start >= prev_end, "overlap or disorder in {src:?}");
        assert!((t.span.end as usize) <= src.len());
        assert!(t.text(src).is_some(), "span splits a character in {src:?}");
        if t.kind != TokenKind::Eof {
            assert!(!t.span.is_empty(), "empty token in {src:?}");
        }
        prev_end = t.span.end;
    }
    for e in &l.errors {
        assert!((e.span.end as usize) <= src.len());
    }
}

#[test]
fn invariants_hold_for_pseudo_random_input() {
    // Deterministic xorshift so a failure is reproducible.
    let alphabet: Vec<&str> = vec![
        "a", "Z", "_", "0", "7", "9", "x", "e", "p", "u", "L", "8", " ", "\n", "\r\n", "\t", "\\",
        "\\\n", "'", "\"", "/", "*", "//", "/*", "*/", ".", "+", "-", "<", ">", "=", "&", "|", "#",
        "@", "é", "日", "(", ")", "{", "}", ";", ",", "?", ":", "!", "~", "^", "%", "[", "]",
        "int", "return", "0x", "1.5", "\\x", "\\0", "ll",
    ];
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..4000 {
        let len = (next() % 24) as usize;
        let mut s = String::new();
        for _ in 0..len {
            s.push_str(alphabet[(next() % alphabet.len() as u64) as usize]);
        }
        check_invariants(&s);
    }
}

#[test]
fn invariants_hold_for_every_short_ascii_string() {
    // Exhaustive over a small alphabet: every string up to length 5.
    let alphabet = ['a', '1', '\'', '"', '\\', '\n', '/', '*', '.', 'x', '-'];
    let mut stack: Vec<String> = vec![String::new()];
    while let Some(s) = stack.pop() {
        check_invariants(&s);
        if s.len() < 5 {
            for c in alphabet {
                let mut t = s.clone();
                t.push(c);
                stack.push(t);
            }
        }
    }
}

// ---- Sprint 00-05: lexical errors as diagnostics ----

mod diagnostics {
    use yek_diagnostics::{DiagnosticSink, RenderOptions, Severity, SourceFile};
    use yek_lexer::{lex, LexErrorKind};

    #[test]
    fn error_codes_are_unique_and_well_formed() {
        use LexErrorKind::*;
        let kinds = [
            InvalidCharacter('@'),
            Unsupported {
                feature: "LEX-09",
                what: "x",
            },
            UnterminatedComment,
            UnterminatedString,
            UnterminatedChar,
            EmptyCharConst,
            MultiCharConst,
            InvalidEscape('q'),
            HexEscapeWithoutDigits,
            EscapeOutOfRange,
            IntegerOverflow,
            MissingHexDigits,
            InvalidDigit('8'),
            InvalidIntSuffix,
            SourceTooLarge,
        ];
        let mut seen = std::collections::BTreeSet::new();
        for k in kinds {
            let c = k.code();
            assert!(c.len() == 5 && c.starts_with("E01"), "{c}");
            assert!(seen.insert(c), "duplicate code {c}");
        }
    }

    #[test]
    fn invalid_character_renders_with_line_and_column() {
        let src = "int main() {\n    int x = @;\n}\n";
        let lexed = lex(src);
        let mut sink = DiagnosticSink::new();
        sink.extend(lexed.errors.iter().map(Into::into));
        assert!(sink.has_errors());
        let file = SourceFile::new("main.c", src);
        let out = sink.render(&file, &RenderOptions::default());
        let expected = "\
error[E0101]: invalid character '@'
 --> main.c:2:13
  |
2 |     int x = @;
  |             ^ not part of any C token

";
        assert_eq!(out, expected);
    }

    #[test]
    fn unsupported_feature_message_keeps_the_feature_id() {
        let lexed = lex("double d = 1.5;");
        let d = lexed.errors[0].to_diagnostic();
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(d.code, Some("E0102"));
        assert!(d.message.contains("LEX-09"), "{}", d.message);
    }

    #[test]
    fn every_error_of_a_bad_file_renders_without_panic() {
        let src = "'' 'ab' \"abc\n 0x 08 12abc /* open";
        let lexed = lex(src);
        assert!(lexed.errors.len() >= 6, "{:?}", lexed.errors);
        let file = SourceFile::new("bad.c", src);
        for e in &lexed.errors {
            let text = yek_diagnostics::render(&e.to_diagnostic(), &file, &Default::default());
            assert!(text.starts_with("error[E01"), "{text}");
            assert!(text.contains("--> bad.c:"), "{text}");
        }
    }
}

#[test]
fn lexer_codes_are_documented() {
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/diagnostics.md"
    ))
    .expect("docs/diagnostics.md");
    for n in 101..=115 {
        let code = format!("| E0{n} |");
        assert!(
            doc.contains(&code),
            "{code} missing from docs/diagnostics.md"
        );
    }
}

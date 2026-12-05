//! Keeps the token tables in sync with `docs/grammar.md` and `docs/c-subset.md`.

use std::collections::BTreeSet;
use std::path::PathBuf;
use yek_lexer::{Keyword, Punct};

fn read_doc(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// All `'literal'` tokens inside the ```ebnf block of grammar.md.
fn grammar_literals() -> BTreeSet<String> {
    let doc = read_doc("grammar.md");
    let mut in_block = false;
    let mut out = BTreeSet::new();
    for line in doc.lines() {
        if line.starts_with("```ebnf") {
            in_block = true;
            continue;
        }
        if in_block && line.starts_with("```") {
            break;
        }
        if !in_block {
            continue;
        }
        let rhs = line.split_once("::=").map_or(line, |(_, r)| r);
        let mut parts = rhs.split('\'');
        parts.next();
        while let Some(lit) = parts.next() {
            out.insert(lit.to_string());
            parts.next();
        }
    }
    out
}

#[test]
fn every_grammar_literal_is_a_supported_keyword_or_a_punctuator() {
    let lits = grammar_literals();
    assert!(lits.len() > 60, "literal extraction looks broken: {lits:?}");
    for lit in &lits {
        let is_kw = Keyword::from_ident(lit).is_some_and(Keyword::is_supported);
        let is_punct = Punct::from_str_exact(lit).is_some();
        assert!(
            is_kw || is_punct,
            "grammar literal '{lit}' is neither a supported keyword nor a punctuator"
        );
    }
}

#[test]
fn every_supported_keyword_is_used_by_the_grammar() {
    let lits = grammar_literals();
    for &k in Keyword::ALL.iter().filter(|k| k.is_supported()) {
        assert!(
            lits.contains(k.as_str()),
            "supported keyword '{}' never appears in the grammar",
            k.as_str()
        );
    }
}

#[test]
fn unsupported_keywords_point_to_real_out_rows() {
    let doc = read_doc("c-subset.md");
    for &k in Keyword::ALL.iter().filter(|k| !k.is_supported()) {
        let id = k.unsupported_feature().unwrap();
        let row = doc
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .unwrap_or_else(|| panic!("{id} (for '{}') not found in c-subset.md", k.as_str()));
        assert!(
            row.contains("| OUT |"),
            "{id} (for '{}') must be an OUT row: {row}",
            k.as_str()
        );
    }
}

#[test]
fn grammar_token_classes_have_a_token_kind() {
    use yek_lexer::TokenKind::*;
    let kinds = [Ident, IntConst, CharConst, StringLiteral];
    let names: BTreeSet<_> = kinds.iter().filter_map(|k| k.class_name()).collect();
    assert_eq!(
        names,
        BTreeSet::from(["IDENT", "INT_CONST", "CHAR_CONST", "STRING_LITERAL"])
    );
}

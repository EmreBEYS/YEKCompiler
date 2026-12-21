//! Consistency checks for the Sprint 00-02 specification documents
//! (`docs/c-subset.md` and `docs/grammar.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn read_doc(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Splits a markdown table row into trimmed cells, honouring `\|` escapes.
fn cells(row: &str) -> Vec<String> {
    let masked = row.replace("\\|", "\u{1}");
    let trimmed = masked.trim().trim_start_matches('|').trim_end_matches('|');
    trimmed
        .split('|')
        .map(|c| c.trim().replace('\u{1}', "|"))
        .collect()
}

fn is_feature_id(s: &str) -> bool {
    match s.split_once('-') {
        Some((prefix, num)) => {
            !prefix.is_empty()
                && prefix.chars().all(|c| c.is_ascii_uppercase())
                && num.len() == 2
                && num.chars().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

#[test]
fn feature_matrix_is_well_formed() {
    let doc = read_doc("c-subset.md");
    let mut ids = BTreeSet::new();
    let mut rows = 0;
    for line in doc.lines().filter(|l| l.starts_with('|')) {
        let c = cells(line);
        if c.is_empty() || !is_feature_id(c[0].as_str()) {
            continue;
        }
        rows += 1;
        assert_eq!(c.len(), 5, "row must have 5 columns: {line}");
        assert!(ids.insert(c[0].clone()), "duplicate feature id {}", c[0]);
        let (scope, sprint, status) = (c[2].as_str(), c[3].as_str(), c[4].as_str());
        match scope {
            "IN" => {
                let n: u32 = sprint
                    .parse()
                    .unwrap_or_else(|_| panic!("{}: IN row needs a sprint number", c[0]));
                assert!((3..=40).contains(&n), "{}: sprint {n} out of range", c[0]);
                assert!(
                    status == "PLANNED" || status == "DONE",
                    "{}: bad status {status}",
                    c[0]
                );
            }
            "OUT" => {
                assert_eq!(sprint, "-", "{}: OUT row must have sprint '-'", c[0]);
                assert!(status.len() > 3, "{}: OUT row needs a reason", c[0]);
                assert!(
                    status != "PLANNED" && status != "DONE",
                    "{}: OUT row cannot have a status",
                    c[0]
                );
            }
            other => panic!("{}: scope must be IN or OUT, got {other}", c[0]),
        }
    }
    assert!(rows >= 50, "feature matrix looks truncated ({rows} rows)");
}

/// The sprint currently being developed. Raise it when a sprint starts; a feature may only be
/// `DONE` once its own sprint has been reached (and, by CONTRIBUTING, only with tests).
const CURRENT_SPRINT: u32 = 12;

#[test]
fn no_feature_is_claimed_done_before_its_sprint() {
    let doc = read_doc("c-subset.md");
    for line in doc.lines().filter(|l| l.starts_with('|')) {
        let c = cells(line);
        if c.is_empty() || !is_feature_id(c[0].as_str()) || c[4] != "DONE" {
            continue;
        }
        let sprint: u32 = c[3].parse().unwrap_or(u32::MAX);
        assert!(
            sprint <= CURRENT_SPRINT,
            "{} claimed DONE but belongs to sprint {}",
            c[0],
            c[3]
        );
    }
}

/// Extracts rule name -> right-hand side from the ```ebnf block.
fn grammar_rules() -> BTreeMap<String, String> {
    let doc = read_doc("grammar.md");
    let mut in_block = false;
    let mut rules: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in doc.lines() {
        if line.starts_with("```ebnf") {
            in_block = true;
            continue;
        }
        if in_block && line.starts_with("```") {
            break;
        }
        if !in_block || line.trim().is_empty() {
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            let name = current.clone().expect("continuation line before any rule");
            let rhs = rules.get_mut(&name).unwrap();
            rhs.push(' ');
            rhs.push_str(line.trim());
        } else {
            let (name, rhs) = line.split_once("::=").expect("rule line needs '::='");
            let name = name.trim().to_string();
            assert!(
                rules.insert(name.clone(), rhs.trim().to_string()).is_none(),
                "rule {name} defined twice"
            );
            current = Some(name);
        }
    }
    assert!(in_block, "no ```ebnf block found");
    rules
}

/// Rule names referenced in a right-hand side, ignoring quoted literals.
fn references(rhs: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut rules, mut tokens) = (BTreeSet::new(), BTreeSet::new());
    let mut word = String::new();
    let mut in_quote = false;
    let mut flush = |word: &mut String| {
        if !word.is_empty() {
            if word.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
                tokens.insert(word.clone());
            } else {
                rules.insert(word.clone());
            }
            word.clear();
        }
    };
    for ch in rhs.chars() {
        if ch == '\'' {
            flush(&mut word);
            in_quote = !in_quote;
        } else if in_quote {
            continue;
        } else if ch.is_ascii_alphanumeric() || ch == '_' {
            word.push(ch);
        } else {
            flush(&mut word);
        }
    }
    flush(&mut word);
    (rules, tokens)
}

#[test]
fn grammar_references_are_defined() {
    let rules = grammar_rules();
    let token_classes: BTreeSet<&str> = ["IDENT", "INT_CONST", "CHAR_CONST", "STRING_LITERAL"]
        .into_iter()
        .collect();
    for (name, rhs) in &rules {
        let (refs, toks) = references(rhs);
        for r in refs {
            assert!(
                rules.contains_key(&r),
                "rule {name} references undefined {r}"
            );
        }
        for t in toks {
            assert!(
                token_classes.contains(t.as_str()),
                "rule {name} uses unknown token class {t}"
            );
        }
    }
}

#[test]
fn every_rule_is_reachable_from_translation_unit() {
    let rules = grammar_rules();
    let mut seen = BTreeSet::new();
    let mut stack = vec!["translation_unit".to_string()];
    while let Some(r) = stack.pop() {
        if !seen.insert(r.clone()) {
            continue;
        }
        let rhs = rules
            .get(&r)
            .unwrap_or_else(|| panic!("undefined rule {r}"));
        stack.extend(references(rhs).0);
    }
    let unreachable: Vec<_> = rules.keys().filter(|k| !seen.contains(*k)).collect();
    assert!(unreachable.is_empty(), "unreachable rules: {unreachable:?}");
}

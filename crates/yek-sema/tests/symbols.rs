//! Symbol table tests (Sprint 00-12): scopes, name spaces, shadowing, lookup, dump.

use yek_diagnostics::Span;
use yek_sema::{AlreadyDeclared, Namespace, ScopeId, ScopeKind, SymbolKind, SymbolTable};

fn sp(start: u32, end: u32) -> Span {
    Span::new(start, end)
}

const ORD: Namespace = Namespace::Ordinary;

#[test]
fn new_table_has_only_the_file_scope() {
    let t = SymbolTable::new();
    assert_eq!(t.current_scope(), ScopeId::FILE);
    assert_eq!(t.depth(), 1);
    assert!(t.is_empty());
    assert_eq!(t.len(), 0);
    assert_eq!(t.scopes().len(), 1);
    let file = t.scope(ScopeId::FILE);
    assert_eq!(file.kind, ScopeKind::File);
    assert_eq!(file.parent, None);
    assert!(file.children.is_empty() && file.symbols.is_empty());
    assert_eq!(t.lookup("x", ORD), None);
    assert_eq!(SymbolTable::default(), t);
}

#[test]
fn insert_and_lookup() {
    let mut t = SymbolTable::with_file_span(sp(0, 100));
    let x = t.insert("x", SymbolKind::Variable, sp(4, 5)).unwrap();
    let f = t.insert("f", SymbolKind::Function, sp(10, 11)).unwrap();
    assert_ne!(x, f);
    assert_eq!(t.lookup("x", ORD), Some(x));
    assert_eq!(t.lookup("f", ORD), Some(f));
    assert_eq!(t.lookup("y", ORD), None);
    let s = t.symbol(x);
    assert_eq!(s.name, "x");
    assert_eq!(s.kind, SymbolKind::Variable);
    assert_eq!(s.namespace(), ORD);
    assert_eq!(s.scope, ScopeId::FILE);
    assert_eq!(s.declarations, vec![sp(4, 5)]);
    assert_eq!(s.first_declaration(), sp(4, 5));
    assert!(!s.is_defined());
    assert_eq!(t.scope(ScopeId::FILE).symbols, vec![x, f]);
    assert_eq!(t.scope(ScopeId::FILE).span, sp(0, 100));
    let names: Vec<_> = t.symbols().map(|(_, s)| s.name.as_str()).collect();
    assert_eq!(names, ["x", "f"]);
    assert_eq!(t.symbols().next().unwrap().0, x);
    assert_eq!(x.index(), 0);
    assert_eq!(f.index(), 1);
}

#[test]
fn lookup_is_case_sensitive_and_exact() {
    let mut t = SymbolTable::new();
    let a = t.insert("abc", SymbolKind::Variable, sp(0, 3)).unwrap();
    assert_eq!(t.lookup("abc", ORD), Some(a));
    for other in ["ABC", "ab", "abcd", "", " abc"] {
        assert_eq!(t.lookup(other, ORD), None, "{other:?}");
    }
}

#[test]
fn duplicate_in_same_scope_is_reported_and_changes_nothing() {
    let mut t = SymbolTable::new();
    let x = t.insert("x", SymbolKind::Variable, sp(0, 1)).unwrap();
    let before = t.clone();
    assert_eq!(
        t.insert("x", SymbolKind::Variable, sp(5, 6)),
        Err(AlreadyDeclared(x))
    );
    // a different kind in the same name space collides too; the caller decides what that means
    assert_eq!(
        t.insert("x", SymbolKind::Function, sp(5, 6)),
        Err(AlreadyDeclared(x))
    );
    assert_eq!(t, before);
}

#[test]
fn tags_and_ordinary_names_do_not_collide() {
    let mut t = SymbolTable::new();
    let var = t.insert("S", SymbolKind::Variable, sp(0, 1)).unwrap();
    let tag = t.insert("S", SymbolKind::StructTag, sp(2, 3)).unwrap();
    assert_ne!(var, tag);
    assert_eq!(t.lookup("S", Namespace::Ordinary), Some(var));
    assert_eq!(t.lookup("S", Namespace::Tag), Some(tag));
    // struct and enum tags share one name space
    assert_eq!(
        t.insert("S", SymbolKind::EnumTag, sp(4, 5)),
        Err(AlreadyDeclared(tag))
    );
    // enumeration constants and typedef names are ordinary identifiers
    assert_eq!(
        t.insert("S", SymbolKind::EnumConstant, sp(6, 7)),
        Err(AlreadyDeclared(var))
    );
    assert_eq!(
        t.insert("S", SymbolKind::Typedef, sp(6, 7)),
        Err(AlreadyDeclared(var))
    );
}

#[test]
fn kinds_know_their_namespace_and_names() {
    use SymbolKind::*;
    let all = [
        Function,
        Variable,
        Parameter,
        Typedef,
        EnumConstant,
        StructTag,
        EnumTag,
    ];
    let mut seen = std::collections::BTreeSet::new();
    for k in all {
        let expected = if matches!(k, StructTag | EnumTag) {
            Namespace::Tag
        } else {
            Namespace::Ordinary
        };
        assert_eq!(k.namespace(), expected, "{k:?}");
        assert!(
            seen.insert(k.as_str()),
            "duplicate dump name {}",
            k.as_str()
        );
        assert!(
            k.describe().starts_with("a ") || k.describe().starts_with("an "),
            "{k:?}"
        );
    }
    assert_eq!(Namespace::Ordinary.as_str(), "ordinary");
    assert_eq!(Namespace::Tag.as_str(), "tag");
}

#[test]
fn scopes_nest_and_shadow() {
    let mut t = SymbolTable::new();
    let outer = t.insert("x", SymbolKind::Variable, sp(0, 1)).unwrap();
    let g = t.insert("g", SymbolKind::Function, sp(2, 3)).unwrap();

    let body = t.push_scope(ScopeKind::Function, sp(10, 90));
    assert_eq!(t.current_scope(), body);
    assert_eq!(t.depth(), 2);
    let param = t.insert("x", SymbolKind::Parameter, sp(11, 12)).unwrap();
    assert_eq!(
        t.lookup("x", ORD),
        Some(param),
        "parameter shadows the file-scope x"
    );
    assert_eq!(t.lookup("g", ORD), Some(g), "outer names stay visible");

    let inner = t.push_scope(ScopeKind::Block, sp(20, 80));
    assert_eq!(t.lookup("x", ORD), Some(param));
    let local = t.insert("x", SymbolKind::Variable, sp(21, 22)).unwrap();
    assert_eq!(t.lookup("x", ORD), Some(local));
    assert_eq!(t.lookup_current("x", ORD), Some(local));
    assert_eq!(t.lookup_current("g", ORD), None);

    assert_eq!(t.pop_scope(), inner);
    assert_eq!(t.lookup("x", ORD), Some(param));
    assert_eq!(t.pop_scope(), body);
    assert_eq!(t.lookup("x", ORD), Some(outer));
    assert_eq!(t.depth(), 1);

    // popped scopes are kept and can still be queried
    assert_eq!(t.lookup_from(inner, "x", ORD), Some(local));
    assert_eq!(t.lookup_from(body, "x", ORD), Some(param));
    assert_eq!(t.lookup_from(inner, "g", ORD), Some(g));
    assert_eq!(t.lookup_in(inner, "g", ORD), None);
    assert_eq!(t.lookup_in(ScopeId::FILE, "x", ORD), Some(outer));
    assert_eq!(t.symbol(local).scope, inner);
    assert_eq!(t.scope(inner).parent, Some(body));
    assert_eq!(t.scope(body).children, vec![inner]);
    assert_eq!(t.scope(ScopeId::FILE).children, vec![body]);
    assert_eq!(
        t.ancestors(inner).collect::<Vec<_>>(),
        vec![inner, body, ScopeId::FILE]
    );
}

#[test]
fn sibling_scopes_do_not_see_each_other() {
    let mut t = SymbolTable::new();
    let a = t.push_scope(ScopeKind::Block, sp(0, 10));
    let in_a = t.insert("v", SymbolKind::Variable, sp(1, 2)).unwrap();
    t.pop_scope();
    let b = t.push_scope(ScopeKind::Block, sp(11, 20));
    assert_eq!(t.lookup("v", ORD), None);
    // the same name is a fresh symbol in the sibling
    let in_b = t.insert("v", SymbolKind::Variable, sp(12, 13)).unwrap();
    assert_ne!(in_a, in_b);
    t.pop_scope();
    assert_eq!(t.scope(ScopeId::FILE).children, vec![a, b]);
    assert_eq!(t.lookup("v", ORD), None);
    assert_eq!(t.lookup_from(a, "v", ORD), Some(in_a));
    assert_eq!(t.lookup_from(b, "v", ORD), Some(in_b));
}

#[test]
fn every_nested_scope_kind_can_be_opened() {
    let mut t = SymbolTable::new();
    for kind in [
        ScopeKind::Function,
        ScopeKind::Prototype,
        ScopeKind::Block,
        ScopeKind::For,
    ] {
        let id = t.push_scope(kind, sp(0, 0));
        assert_eq!(t.scope(id).kind, kind);
        assert_eq!(t.pop_scope(), id);
    }
    let names: Vec<_> = t.scopes().map(|(_, s)| s.kind.as_str()).collect();
    assert_eq!(names, ["file", "function", "prototype", "block", "for"]);
}

#[test]
#[should_panic(expected = "cannot pop the file scope")]
fn popping_the_file_scope_panics() {
    SymbolTable::new().pop_scope();
}

#[test]
#[should_panic(expected = "only the root can be a file scope")]
fn a_second_file_scope_panics() {
    SymbolTable::new().push_scope(ScopeKind::File, sp(0, 0));
}

#[test]
fn declarations_and_definitions() {
    let mut t = SymbolTable::new();
    let f = t.insert("f", SymbolKind::Function, sp(4, 5)).unwrap();
    t.add_declaration(f, sp(20, 21));
    assert_eq!(t.symbol(f).declarations, vec![sp(4, 5), sp(20, 21)]);
    assert_eq!(t.define(f, sp(40, 41)), Ok(()));
    assert_eq!(t.symbol(f).definition, Some(sp(40, 41)));
    assert!(t.symbol(f).is_defined());
    // a second definition is refused and the first one is kept
    assert_eq!(t.define(f, sp(60, 61)), Err(sp(40, 41)));
    assert_eq!(t.symbol(f).definition, Some(sp(40, 41)));
}

#[test]
fn dump_shows_the_tree() {
    let mut t = SymbolTable::with_file_span(sp(0, 50));
    let f = t.insert("f", SymbolKind::Function, sp(4, 5)).unwrap();
    t.add_declaration(f, sp(14, 15));
    t.define(f, sp(14, 15)).unwrap();
    t.push_scope(ScopeKind::Function, sp(15, 50));
    t.insert("n", SymbolKind::Parameter, sp(20, 21)).unwrap();
    t.push_scope(ScopeKind::Block, sp(30, 40));
    t.pop_scope();
    t.pop_scope();
    t.insert("S", SymbolKind::StructTag, sp(45, 46)).unwrap();
    assert_eq!(
        t.dump(),
        "scope 0 file 0..50\n\
         \x20 function f decl 4..5,14..15 def 14..15\n\
         \x20 struct-tag S decl 45..46\n\
         \x20 scope 1 function 15..50\n\
         \x20   parameter n decl 20..21\n\
         \x20   scope 2 block 30..40\n"
    );
}

#[test]
fn deep_nesting_and_many_symbols() {
    // 2,000 nested scopes, each shadowing `x` and adding a unique name
    let mut t = SymbolTable::new();
    let mut ids = Vec::new();
    for i in 0..2_000u32 {
        t.push_scope(ScopeKind::Block, sp(i, i + 1));
        ids.push(t.insert("x", SymbolKind::Variable, sp(i, i + 1)).unwrap());
        t.insert(&format!("v{i}"), SymbolKind::Variable, sp(i, i + 1))
            .unwrap();
    }
    assert_eq!(t.depth(), 2_001);
    assert_eq!(
        t.lookup("v0", ORD).map(|id| t.symbol(id).name.clone()),
        Some("v0".into())
    );
    for i in (0..2_000).rev() {
        assert_eq!(t.lookup("x", ORD), Some(ids[i]));
        t.pop_scope();
    }
    assert_eq!(t.lookup("x", ORD), None);
    assert_eq!(t.len(), 4_000);
    assert_eq!(t.scopes().len(), 2_001);

    // 10,000 names in one scope
    let mut t = SymbolTable::new();
    for i in 0..10_000u32 {
        t.insert(&format!("n{i}"), SymbolKind::Variable, sp(i, i + 1))
            .unwrap();
    }
    for i in (0..10_000u32).step_by(997) {
        let id = t.lookup(&format!("n{i}"), ORD).unwrap();
        assert_eq!(t.symbol(id).first_declaration(), sp(i, i + 1));
    }
}

/// A seeded random walk of pushes, pops and inserts, checked against a simple model
/// (a stack of name lists searched innermost first).
#[test]
fn random_operations_match_a_model() {
    let mut seed: u64 = 0x5eed_1234_abcd_0012;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let names = ["a", "b", "c", "d", "e", "f"];
    for _round in 0..200 {
        let mut t = SymbolTable::new();
        let mut model: Vec<Vec<(&str, Namespace, yek_sema::SymbolId)>> = vec![Vec::new()];
        for _ in 0..200 {
            match next() % 4 {
                0 => {
                    t.push_scope(ScopeKind::Block, sp(0, 0));
                    model.push(Vec::new());
                }
                1 if model.len() > 1 => {
                    t.pop_scope();
                    model.pop();
                }
                _ => {
                    let name = names[(next() % names.len() as u64) as usize];
                    let kind = if next() % 5 == 0 {
                        SymbolKind::StructTag
                    } else {
                        SymbolKind::Variable
                    };
                    let ns = kind.namespace();
                    let top = model.last_mut().unwrap();
                    let existing = top.iter().find(|(n, s, _)| *n == name && *s == ns);
                    match (t.insert(name, kind, sp(0, 0)), existing) {
                        (Ok(id), None) => top.push((name, ns, id)),
                        (Err(AlreadyDeclared(id)), Some(&(_, _, want))) => assert_eq!(id, want),
                        (got, want) => panic!("insert {name}: table {got:?}, model {want:?}"),
                    }
                }
            }
            assert_eq!(t.depth(), model.len());
            for name in names {
                for ns in [Namespace::Ordinary, Namespace::Tag] {
                    let want = model.iter().rev().find_map(|scope| {
                        scope
                            .iter()
                            .find(|(n, s, _)| *n == name && *s == ns)
                            .map(|e| e.2)
                    });
                    assert_eq!(t.lookup(name, ns), want, "{name} in {ns:?}");
                }
            }
        }
    }
}

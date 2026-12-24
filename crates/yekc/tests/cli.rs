//! End-to-end tests that run the real `yekc` binary.

use std::process::Command;

fn yekc(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_yekc"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn version_prints_and_exits_zero() {
    let o = yekc(&["--version"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout).trim(),
        format!("yekc {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_mentions_usage() {
    let o = yekc(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&o.stdout).contains("USAGE"));
}

#[test]
fn unknown_option_is_usage_error() {
    let o = yekc(&["--bogus"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("unknown option"));
}

/// Writes `text` to a unique temp file and returns its path.
fn temp_c(name: &str, text: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("yekc-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn valid_input_is_honestly_unimplemented() {
    let f = temp_c(
        "ok.c",
        "int main(void) { return 0; }
",
    );
    let o = yekc(&[f.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&o.stderr).contains("not implemented"));
}

#[test]
fn lexical_error_is_rendered_with_location_and_exits_one() {
    let f = temp_c(
        "bad.c",
        "int main(void) {
    int x = @;
}
",
    );
    let path = f.to_str().unwrap();
    let o = yekc(&[path]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("error[E0101]: invalid character '@'"), "{err}");
    assert!(err.contains(&format!("{path}:2:13")), "{err}");
    assert!(err.contains("2 |     int x = @;"), "{err}");
    assert!(err.contains("aborting due to 1 error"), "{err}");
    assert!(!err.contains("not implemented"), "{err}");
}

#[test]
fn missing_file_exits_one() {
    let o = yekc(&["no/such/file.c"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("cannot read"));
}

#[test]
fn syntax_error_is_rendered_with_location_and_exits_one() {
    let f = temp_c(
        "syntax.c",
        "int main(void) {
    return 0
}
",
    );
    let path = f.to_str().unwrap();
    let o = yekc(&[path]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("error[E0201]: expected `;` after `return`, found `}`"),
        "{err}"
    );
    assert!(err.contains(&format!("{path}:3:1")), "{err}");
    assert!(!err.contains("not implemented"), "{err}");
}

#[test]
fn several_functions_parse_and_reach_the_unimplemented_stage() {
    let f = temp_c(
        "funcs.c",
        "int add(int a, int b);
int fact(int n) { if (n <= 1) return 1; return n * fact(n - 1); }
int main(void) { return add(fact(3), 1); }
",
    );
    let o = yekc(&[f.to_str().unwrap()]);
    assert_eq!(
        o.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}

#[test]
fn redefinition_is_rendered_and_exits_one() {
    let f = temp_c(
        "redef.c",
        "int f(void) { return 0; }
int f(void) { return 1; }
int main(void) { return f(); }
",
    );
    let path = f.to_str().unwrap();
    let o = yekc(&[path]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("error[E0301]: redefinition of function `f`"),
        "{err}"
    );
    assert!(err.contains(&format!("{path}:2:5")), "{err}");
    assert!(err.contains("previous definition here"), "{err}");
    assert!(err.contains("aborting due to 1 error"), "{err}");
    assert!(!err.contains("not implemented"), "{err}");
}

#[test]
fn kind_conflict_is_rendered_and_exits_one() {
    let f = temp_c(
        "kind.c",
        "int x = 1;
int x(void);
int main(void) { return 0; }
",
    );
    let path = f.to_str().unwrap();
    let o = yekc(&[path]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("error[E0302]: `x` redeclared as a different kind of symbol"),
        "{err}"
    );
    assert!(err.contains(&format!("{path}:2:5")), "{err}");
}

#[test]
fn syntax_errors_suppress_semantic_analysis() {
    // the redefinition is not reported: sema runs only on a file that parsed cleanly
    let f = temp_c(
        "both.c",
        "int f(void) { return 0; }
int f(void) { return 1 }
",
    );
    let o = yekc(&[f.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("E0201"), "{err}");
    assert!(!err.contains("E0301"), "{err}");
}

#[test]
fn prototypes_and_tentative_definitions_are_accepted() {
    let f = temp_c(
        "tentative.c",
        "int g;
int g = 2;
int g;
int sq(int);
int sq(int n) { return n * n; }
int main(void) { return sq(g); }
",
    );
    let o = yekc(&[f.to_str().unwrap()]);
    assert_eq!(
        o.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}

#[test]
fn scope_errors_are_rendered_and_exit_one() {
    let f = temp_c(
        "scopes.c",
        "int main(void) {
    int x = 1;
    int x = 2;
    return x + y;
}
",
    );
    let path = f.to_str().unwrap();
    let o = yekc(&[path]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("error[E0303]: `x` is already declared in this scope"),
        "{err}"
    );
    assert!(err.contains(&format!("{path}:3:9")), "{err}");
    assert!(
        err.contains("error[E0304]: use of undeclared identifier `y`"),
        "{err}"
    );
    assert!(err.contains(&format!("{path}:4:16")), "{err}");
    assert!(err.contains("aborting due to 2 errors"), "{err}");
}

#[test]
fn type_errors_are_rendered_and_exit_one() {
    let f = temp_c(
        "types.c",
        "int f(int);
long f(int);
int main(void) {
    const int x = 1;
    x = 2;
    return x;
}
",
    );
    let path = f.to_str().unwrap();
    let o = yekc(&[path]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("error[E0309]: conflicting types for `f`"),
        "{err}"
    );
    assert!(err.contains(&format!("{path}:2:6")), "{err}");
    assert!(
        err.contains("error[E0310]: cannot modify const variable `x`"),
        "{err}"
    );
    assert!(err.contains(&format!("{path}:5:5")), "{err}");
    assert!(err.contains("aborting due to 2 errors"), "{err}");
}

#[test]
fn expression_errors_are_rendered_and_exit_one() {
    let f = temp_c(
        "exprs.c",
        "int add(int a, int b) { return a + b; }
int main(void) {
    1 = 2;
    return add((char)3);
}
",
    );
    let path = f.to_str().unwrap();
    let o = yekc(&[path]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("error[E0311]: cannot assign to this expression"),
        "{err}"
    );
    assert!(err.contains(&format!("{path}:3:5")), "{err}");
    assert!(
        err.contains("error[E0316]: wrong number of arguments to `add`: expected 2, found 1"),
        "{err}"
    );
    assert!(err.contains("aborting due to 2 errors"), "{err}");
}

#[test]
fn function_errors_are_rendered_and_exit_one() {
    let f = temp_c(
        "functions.c",
        "void log(int) { return 1; }
int main(void) {
    break;
    return;
}
",
    );
    let path = f.to_str().unwrap();
    let o = yekc(&[path]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    for (code, at) in [
        ("E0324", "1:10"),
        ("E0321", "1:24"),
        ("E0323", "3:5"),
        ("E0322", "4:5"),
    ] {
        assert!(err.contains(&format!("error[{code}]")), "{code}: {err}");
        assert!(err.contains(&format!("{path}:{at}")), "{at}: {err}");
    }
    assert!(err.contains("aborting due to 4 errors"), "{err}");
}

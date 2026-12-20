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

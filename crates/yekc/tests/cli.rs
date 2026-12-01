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

#[test]
fn compile_is_honestly_unimplemented() {
    let o = yekc(&["hello.c"]);
    assert_eq!(o.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&o.stderr).contains("not implemented"));
}

//! Command-line handling and pipeline orchestration for `yekc`.
//!
//! Sprint 00-01 implements `--help` and `--version`; Sprint 00-05 reads each input, lexes it and
//! prints lexical errors as rendered diagnostics; Sprint 00-11 parses it too and prints syntax errors; Sprint 00-12 adds
//! semantic analysis (`yek_sema::analyze`) and prints its errors. Argument parsing is
//! hand-written on `std` to keep the dependency set empty (see ADR-0004).
//! The parser is a pure function over a string slice so it is unit-testable
//! without spawning processes.

/// Crate version, injected by Cargo from the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Process exit codes used by `yekc`.
pub mod exit {
    /// Success.
    pub const OK: i32 = 0;
    /// The input had errors (or could not be read); diagnostics were printed.
    pub const COMPILE_ERROR: i32 = 1;
    /// Command-line usage error.
    pub const USAGE: i32 = 2;
    /// Feature planned but not yet implemented.
    pub const UNIMPLEMENTED: i32 = 3;
}

/// A successfully parsed command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Print usage text.
    Help,
    /// Print the version string.
    Version,
    /// Compile the given input files (pipeline arrives in later sprints).
    Compile {
        /// Input source file paths, in command-line order.
        inputs: Vec<String>,
    },
}

/// A command-line error, carrying a user-facing message.
#[derive(Debug, PartialEq, Eq)]
pub struct UsageError(pub String);

/// Parses arguments (excluding `argv[0]`).
pub fn parse_args<S: AsRef<str>>(args: &[S]) -> Result<Command, UsageError> {
    let mut inputs = Vec::new();
    for a in args {
        match a.as_ref() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            s if s.starts_with('-') && s != "-" => {
                return Err(UsageError(format!("unknown option '{s}'")));
            }
            s => inputs.push(s.to_owned()),
        }
    }
    if inputs.is_empty() {
        Ok(Command::Help)
    } else {
        Ok(Command::Compile { inputs })
    }
}

/// Usage text.
pub fn help_text() -> String {
    format!(
        "yekc {VERSION} - YEKCompiler, an ahead-of-time C17 (subset) compiler\n\n\
         USAGE:\n    yekc [OPTIONS] <input.c>...\n\n\
         OPTIONS:\n    -h, --help       Print this help\n    -V, --version    Print version\n\n\
         NOTE: compilation is not implemented yet (Sprint 00-01: foundation only).\n"
    )
}

/// Reads, parses and analyzes every input, printing diagnostics to `err`. Returns true if any input failed.
fn check_inputs(inputs: &[String], err: &mut dyn std::io::Write) -> bool {
    use yek_diagnostics::{DiagnosticSink, RenderOptions, SourceFile};
    let mut failed = false;
    for path in inputs {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                let _ = writeln!(err, "yekc: error: cannot read '{path}': {e}");
                failed = true;
                continue;
            }
        };
        // lexical errors come first in the parser's diagnostics, then syntax errors
        let parsed = yek_parser::parse_translation_unit(&text);
        let mut sink = DiagnosticSink::new();
        sink.extend(parsed.diagnostics);
        // semantic analysis runs only on a tree without syntax errors (the parser returns no partial tree)
        if let Some(unit) = &parsed.value {
            sink.extend(yek_sema::analyze(unit, yek_sema::DataModel::host()).diagnostics);
        }
        if sink.has_errors() {
            failed = true;
            let file = SourceFile::new(path.as_str(), text);
            let _ = err.write_all(sink.render(&file, &RenderOptions::default()).as_bytes());
            if let Some(summary) = sink.summary() {
                let _ = writeln!(err, "{summary} ({path})");
            }
        }
    }
    failed
}

/// Runs `yekc` with the given arguments, writing to the supplied streams.
/// Returns the process exit code.
pub fn run<S: AsRef<str>>(
    args: &[S],
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32 {
    match parse_args(args) {
        Ok(Command::Help) => {
            let _ = out.write_all(help_text().as_bytes());
            exit::OK
        }
        Ok(Command::Version) => {
            let _ = writeln!(out, "yekc {VERSION}");
            exit::OK
        }
        Ok(Command::Compile { inputs }) => {
            if check_inputs(&inputs, err) {
                return exit::COMPILE_ERROR;
            }
            let _ = writeln!(
                err,
                "yekc: error: compilation is not implemented yet ({} input file(s) given)",
                inputs.len()
            );
            exit::UNIMPLEMENTED
        }
        Err(UsageError(msg)) => {
            let _ = writeln!(err, "yekc: error: {msg}\nTry 'yekc --help'.");
            exit::USAGE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_args_prints_help() {
        assert_eq!(parse_args::<&str>(&[]), Ok(Command::Help));
    }

    #[test]
    fn version_flags() {
        assert_eq!(parse_args(&["--version"]), Ok(Command::Version));
        assert_eq!(parse_args(&["-V"]), Ok(Command::Version));
    }

    #[test]
    fn help_wins_over_inputs() {
        assert_eq!(parse_args(&["a.c", "--help"]), Ok(Command::Help));
    }

    #[test]
    fn collects_inputs() {
        assert_eq!(
            parse_args(&["a.c", "b.c"]),
            Ok(Command::Compile {
                inputs: vec!["a.c".into(), "b.c".into()]
            })
        );
    }

    #[test]
    fn rejects_unknown_option() {
        assert_eq!(
            parse_args(&["--bogus"]),
            Err(UsageError("unknown option '--bogus'".into()))
        );
    }

    #[test]
    fn run_exit_codes() {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        assert_eq!(run(&["--version"], &mut o, &mut e), exit::OK);
        assert_eq!(String::from_utf8(o).unwrap(), format!("yekc {VERSION}\n"));
        let (mut o, mut e) = (Vec::new(), Vec::new());
        assert_eq!(run(&["--nope"], &mut o, &mut e), exit::USAGE);
    }

    #[test]
    fn unreadable_input_is_a_compile_error() {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        assert_eq!(
            run(&["definitely/missing.c"], &mut o, &mut e),
            exit::COMPILE_ERROR
        );
        assert!(String::from_utf8(e).unwrap().contains("cannot read"));
    }
}

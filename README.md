# YEKCompiler

An open-source, ahead-of-time compiler for a documented subset of **C17**, written in Rust.
CLI: `yekc`. License: MIT.

> **Status: Sprint 00-07 (expression parser).** `yekc` cannot compile anything yet (the lexer and the expression parser exist as libraries only). Only `--help` and
> `--version` work. No C feature is supported, and no compatibility with GCC/Clang is claimed.
> The planned language scope is in [docs/c-subset.md](docs/c-subset.md) and [docs/grammar.md](docs/grammar.md); the token vocabulary is in [docs/tokens.md](docs/tokens.md) and the lexer in [docs/lexer.md](docs/lexer.md).

## Goals
- Not a new language: we implement existing C (starting with a documented C17 subset).
- Own front end: preprocessor, lexer, parser, AST, symbol table, semantic analysis and IR are written in this
  repository. No off-the-shelf C parser or lexer is used.
- Targets: x86-64 and ARM64 on Windows, Linux and macOS.
- Backends: V1 LLVM, V2 independent native code generator, V3 advanced optimization.

## Pipeline
```
C source -> Preprocessor -> Lexer -> Parser -> AST -> Semantic Analyzer
         -> YEK IR -> Optimizer -> Backend -> Object file -> Linker -> Executable
```
See [docs/architecture.md](docs/architecture.md), [ROADMAP.md](ROADMAP.md), [docs/c-subset.md](docs/c-subset.md),
[docs/grammar.md](docs/grammar.md) and [docs/adr](docs/adr).

## Build and test
Requires the Rust toolchain pinned in `rust-toolchain.toml` (installed automatically by `rustup`).
On Windows you also need the MSVC Build Tools ("Desktop development with C++").
```
cargo build
cargo test --workspace
cargo run -- --version
```

## Repository layout
| Path | Purpose |
|---|---|
| `crates/yekc` | Thin binary; calls `yek-driver` |
| `crates/yek-driver` | CLI parsing, pipeline orchestration |
| `crates/yek-diagnostics` | Spans, source files, diagnostics and their rendering |
| `crates/yek-preprocessor`, `yek-lexer`, `yek-ast`, `yek-parser` | Front end (`yek-ast`: syntax tree, visitor, text dump) |
| `crates/yek-sema` | Symbols, scopes, types, checking |
| `crates/yek-ir`, `yek-opt` | YEK IR and optimizer |
| `crates/yek-backend` | Backend trait, LLVM backend |

Crates other than the driver are empty placeholders until their sprints.

## Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md). Versioning follows [SemVer](https://semver.org); pre-1.0 releases are `0.x`.

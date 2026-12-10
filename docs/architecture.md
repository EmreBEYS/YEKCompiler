# Architecture

## Stage and crate map
| Stage | Crate | Input -> Output |
|---|---|---|
| Driver | `yek-driver` | args -> orchestrates all stages |
| Diagnostics | `yek-diagnostics` | shared by every stage |
| Preprocess | `yek-preprocessor` | source text -> preprocessed text with source map |
| Lex | `yek-lexer` | text -> tokens |
| Parse | `yek-parser`, `yek-ast` | tokens -> AST |
| Semantics | `yek-sema` | AST -> typed AST / symbol info |
| IR | `yek-ir` | typed AST -> YEK IR (CFG) |
| Optimize | `yek-opt` | IR -> IR |
| Backend | `yek-backend` | IR -> object file (LLVM in V1) |
| Link | `yek-driver` | object files -> executable via the system linker |

## Dependency rules (enforced in review; may be enforced by a script later)
```
yekc -> yek-driver -> everything below
yek-parser -> yek-lexer, yek-ast, yek-diagnostics
yek-ast    -> yek-diagnostics (Span only)
yek-sema   -> yek-ast, yek-diagnostics
yek-ir     -> yek-ast/yek-sema (lowering only), yek-diagnostics
yek-opt    -> yek-ir
yek-backend-> yek-ir
```
- Dependencies point downstream only; no cycles. The IR must not depend on the parser, so that the V2 native
  backend consumes only `yek-ir`.
- Only `yek-backend` (LLVM) may depend on LLVM bindings and, if needed, use `unsafe`.

## Why a workspace of small crates
Cargo compiles crates as units, so splitting gives incremental builds and parallel compilation. Crate boundaries
also make the public API of each stage explicit and prevent back-edges such as the lexer calling semantic code.
The cost is more manifests; we accept it because the roadmap has 40+ sprints touching different stages.

## Testing strategy
1. Unit tests next to the code (`#[cfg(test)]`).
2. Integration tests in `tests/` of each crate; CLI tests run the real binary (`CARGO_BIN_EXE_yekc`).
3. Golden/snapshot tests for lexer, parser and IR dumps (from Sprint 04).
4. Differential testing against the system C compiler (Sprint 33), fuzzing (Sprint 34), benchmarks (Sprint 35).
5. Regression rule: every fixed bug gets a test. Test and benchmark results are real output only.

## CI
`.github/workflows/ci.yml` runs fmt, clippy (`-D warnings`) and tests on Ubuntu, Windows and macOS. ARM64 runners
are added at Sprint 36. The workflow has not yet run on GitHub.

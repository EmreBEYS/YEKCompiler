# ADR-0001: Implement in Rust
- Status: Accepted
- Date: 2026-12-01

## Context
A compiler manipulates large, linked data structures (ASTs, CFGs) and must be memory-safe and fast.
## Decision
Rust, edition 2021, toolchain pinned in `rust-toolchain.toml` (1.100.1).
## Alternatives considered
- C/C++: no memory safety guarantees; undefined behavior in the compiler itself is costly to debug.
- OCaml/Haskell: excellent for ASTs but weaker native-tool and LLVM ecosystem and FFI story.
## Consequences
Algebraic data types and pattern matching suit AST/IR work. Borrow checker pushes arena/index-based graphs.
`unsafe` is forbidden by workspace lint except where justified (ADR required).

# ADR-0004: Dependency policy and CLI parsing
- Status: Accepted
- Date: 2026-12-01

## Context
The goal is to learn and own the compiler core; supply-chain surface should stay small.
## Decision
- Core front-end crates have zero third-party runtime dependencies.
- Any dependency is added with an exact version requirement (`=x.y.z`), `Cargo.lock` is committed, and the
  reason is stated in the PR/ADR. CI will add `cargo audit`/`cargo deny` once there are dependencies.
- Allowed later with justification: LLVM bindings (backend only), a test/snapshot crate (dev-dependency),
  a fuzzing harness (Sprint 34).
- CLI parsing is hand-written on `std` for now (two flags). Revisit `clap` when the option set grows
  (Sprint 37); that decision gets its own ADR.
## Alternatives considered
- `clap` now: convenient, but adds ~dozens of transitive crates for two flags.
## Consequences
Argument handling is a pure function (`parse_args`), easy to unit test.

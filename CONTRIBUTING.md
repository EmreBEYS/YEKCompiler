# Contributing

## Git workflow
- `main` is always green (build, tests, fmt, clippy).
- Work on branches named `sprint/NN-NN-topic` (e.g. `sprint/00-02-grammar-scope`) or `fix/...`.
- Commits follow Conventional Commits (`feat:`, `fix:`, `docs:`, `test:`, `refactor:`, `ci:`, `chore:`).
- Merges into `main` go through pull requests with CI passing. Pushes, merges and releases are done only with
  the maintainer's explicit approval.
- Releases are tagged `vMAJOR.MINOR.PATCH` (SemVer). V1 = `1.0.0`; before that, `0.x`.

## Quality gates
```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
## Rules
- Architecture decisions are recorded as ADRs in `docs/adr` (template: `docs/adr/0000-template.md`).
- `unsafe` is forbidden workspace-wide. A crate that needs it (e.g. LLVM FFI) must opt out locally with a
  written justification in an ADR.
- Dependencies are added only with an ADR or a PR justification, and are pinned (see ADR-0004).
- Do not claim support for a C feature unless it has tests. Never fabricate benchmark or test output.

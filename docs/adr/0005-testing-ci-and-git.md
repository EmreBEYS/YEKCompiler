# ADR-0005: Testing, CI and Git workflow
- Status: Accepted
- Date: 2026-12-01

## Decision
- Gates: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`.
- CI: GitHub Actions on ubuntu, windows, macos (matrix). ARM64 added in Sprint 36.
- Git: trunk-based on `main` with short-lived `sprint/NN-NN-*` branches, Conventional Commits, SemVer tags.
- No push, merge or release without maintainer approval.
## Alternatives considered
- Git Flow: too heavy for a small team.
- Pre-commit hooks only: not enforceable on contributors' machines; CI is the source of truth.
## Consequences
CI must be proven on a real GitHub run before it is called verified.

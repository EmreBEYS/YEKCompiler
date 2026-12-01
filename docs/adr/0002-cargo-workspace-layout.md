# ADR-0002: Multi-crate Cargo workspace
- Status: Accepted
- Date: 2026-12-01

## Context
Stages have distinct dependencies and lifetimes; V2 must reuse the IR without the front end.
## Decision
One crate per pipeline stage under `crates/`, a thin `yekc` binary, shared `[workspace.package]` and
`[workspace.lints]`. Dependency direction is downstream-only (see docs/architecture.md).
## Alternatives considered
- Single crate with modules: simpler, but boundaries are not compiler-enforced and builds are not parallel.
- Many fine-grained crates up front (e.g. token vs. lexer): premature; split when a real need appears.
## Consequences
Stage crates are empty placeholders until their sprints. Crate list may be revised by a new ADR.

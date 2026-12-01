# ADR-0003: LLVM first, own backend second
- Status: Accepted
- Date: 2026-12-01

## Context
Roadmap: V1 LLVM, V2 native backend, V3 advanced optimization.
## Decision
`yek-backend` defines a backend interface that consumes only `yek-ir`. V1 implements it with LLVM. LLVM
integration method (inkwell vs. llvm-sys vs. emitting textual `.ll` and invoking `llc`/`clang`) is deferred to
Sprint 25 and decided in its own ADR with a spike, because it is Windows-sensitive (prebuilt LLVM availability).
## Alternatives considered
- Native backend first: delays end-to-end results by many sprints and removes a correctness oracle.
## Consequences
LLVM output serves as a reference when the V2 backend is validated. No LLVM dependency exists in Sprint 00-01.

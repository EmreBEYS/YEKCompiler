# ADR-0006: V1 C subset scope and grammar
- Status: Accepted (pending Sprint 00-02 approval)
- Date: 2026-12-02

## Context
The roadmap (Sprints 03-31) builds the front end and LLVM back end for "a documented C17 subset", but the
subset was not defined. Without it, sprint scopes drift and "supported" has no meaning.

## Decision
- The subset is defined in `docs/c-subset.md` (feature matrix with stable IDs) and `docs/grammar.md` (EBNF).
  Those two files are the source of truth; code and tests reference feature IDs.
- V1 is **integer-only**: no `float`/`double`, because the roadmap has no sprint for floating-point code
  generation or its ABI. This is recorded as TYPE-11 (`OUT`) and must be re-decided before 1.0.
- Excluded for V1: `union`, bit-fields, VLAs, function pointers, `switch`, `goto`, `#`/`##`, variadic
  *definitions*, designated initializers, compound literals, all `_`-keywords except `_Bool`.
- `typedef`, `enum`, `struct`, `static`, `extern`, `const` are included (needed to use real system headers).
- Parenthesised declarators are omitted from the grammar, which keeps declarators simple and enforces the
  function-pointer exclusion at the syntax level.
- Implementation-defined choices (data models LP64/LLP64, signed `char` everywhere) are fixed in
  `docs/c-subset.md` section 3.
- Out-of-scope input yields an explicit `unsupported` diagnostic, never a silent miscompile.
- A test (`crates/yekc/tests/docs.rs`) checks the feature table format and the grammar's internal
  consistency, so the documents cannot rot unnoticed.

## Alternatives considered
- Full C17: unbounded scope, not achievable in 40 sprints with tests for every feature.
- Include `switch`/function pointers now: both add significant lowering/ABI work that has no sprint.
- Include floating point: needs SSE/NEON ABI work and its own sprint(s); deferred explicitly rather than
  half-supported.

## Consequences
- Many real-world headers use `union`, function pointers or floating point. LIB-01 therefore targets a
  *documented list of programs*, not arbitrary system headers; that list is written in Sprint 31.
- Re-opening an `OUT` row requires an ADR and a roadmap change.
- `char` signedness on ARM64 Linux deviates from the platform default; revisit in Sprint 36.

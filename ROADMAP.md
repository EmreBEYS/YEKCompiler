# Roadmap

Only the active sprint is developed. Each sprint ends with a review; the next sprint starts only after approval.
Status legend: DONE (verified), ACTIVE, PLANNED.

## V1: LLVM backend (Sprints 00-01 .. 00-40)
| # | Sprint | Status |
|---|---|---|
| 01 | Project foundation and architecture | DONE locally (GitHub CI run not yet verified) |
| 02 | C grammar and scope (documented C17 subset) | DONE locally (GitHub CI run not yet verified) |
| 03 | Token system | DONE locally (GitHub CI run not yet verified) |
| 04 | Lexer | DONE locally (GitHub CI run not yet verified) |
| 05 | Diagnostics | DONE locally (GitHub CI run not yet verified) |
| 06 | AST | DONE locally (GitHub CI run not yet verified) |
| 07 | Expression parser | DONE locally (GitHub CI run not yet verified) |
| 08 | Declaration parser | DONE locally (GitHub CI run not yet verified) |
| 09 | Statement parser | DONE locally (GitHub CI run not yet verified) |
| 10 | Loop parser | ACTIVE (awaiting approval) |
| 11 | Function parser | ACTIVE (awaiting approval) |
| 12 | Symbol table | ACTIVE (awaiting approval) |
| 13 | Scope management | ACTIVE (awaiting approval) |
| 14 | Type system | ACTIVE (awaiting approval) |
| 15 | Type checking | ACTIVE (awaiting approval) |
| 16 | Function semantics | ACTIVE (awaiting approval) |
| 17 | Semantic diagnostics | PLANNED |
| 18 | YEK IR | PLANNED |
| 19 | IR lowering | PLANNED |
| 20 | Control-flow graph | PLANNED |
| 21 | IR verifier | PLANNED |
| 22 | Constant folding | PLANNED |
| 23 | Constant propagation | PLANNED |
| 24 | Dead code elimination | PLANNED |
| 25 | LLVM integration | PLANNED |
| 26 | LLVM code generation | PLANNED |
| 27 | Linker integration | PLANNED |
| 28 | Arrays and pointers | PLANNED |
| 29 | Structs and global variables | PLANNED |
| 30 | Preprocessor | PLANNED |
| 31 | C standard library integration | PLANNED |
| 32 | Multiple translation units | PLANNED |
| 33 | Differential testing | PLANNED |
| 34 | Fuzz testing | PLANNED |
| 35 | Benchmarks | PLANNED |
| 36 | ARM64 and x86-64 validation | PLANNED |
| 37 | CLI and packaging | PLANNED |
| 38 | Documentation | PLANNED |
| 39 | Regression and stabilization | PLANNED |
| 40 | V1 release (1.0.0) | PLANNED |

## V2: Native backend (Sprints 01-01 .. 01-22)
SSA, dominator tree, data-flow and liveness analysis, instruction selection, register allocation and spilling,
stack frames, x86-64 assembly/ABI/encoding, ELF, PE/COFF, ARM64 backend and ABI, Mach-O, native backend testing,
LLVM comparison, performance work, V2 release.

## V3: Optimization and systems (Sprints 02-01 .. 02-22)
Pass manager, CSE, GVN, alias analysis, inlining, tail calls, LICM, loop unrolling, strength reduction,
instruction scheduling, SIMD, interprocedural analysis, LTO, PGO, parallel and incremental compilation, DWARF,
freestanding C, linker prototype, C compliance testing, GCC/Clang benchmarks, V3 release.

## Sprint 00-01 acceptance criteria
- [x] Workspace layout, module boundaries and dependency rules documented
- [x] `yekc --help` / `--version` work, with defined exit codes
- [x] README, ROADMAP, ADRs, CONTRIBUTING, LICENSE
- [x] CI workflow (Linux, Windows, macOS) written
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub (requires push, which needs approval)

## Sprint 00-02 acceptance criteria
- [x] Feature matrix with stable IDs, IN/OUT scope and target sprints: [docs/c-subset.md](docs/c-subset.md)
- [x] EBNF grammar of the subset, precedence table, known ambiguities: [docs/grammar.md](docs/grammar.md)
- [x] Implementation-defined choices fixed (data models, `char` signedness)
- [x] ADR-0006 records the scope decisions and exclusions
- [x] Docs consistency tests (`crates/yekc/tests/docs.rs`): table format, unique IDs, no premature DONE,
      grammar references defined and reachable
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub (requires push)
- [ ] Maintainer approval of open decisions below

### Open decisions for the maintainer (change them before approving if you disagree)
1. V1 is integer-only (no `float`/`double`). Floating point has no sprint; add one or accept the limit.
2. `switch` and `goto` are OUT of V1.
3. `char` is signed on every target.
4. Function pointers, `union`, bit-fields, `#`/`##` are OUT of V1.

## Sprint 00-03 acceptance criteria
- [x] `Span` (byte range) in `yek-diagnostics`
- [x] `Token`, `TokenKind`, `Keyword` (all 44 C17 keywords, unsupported ones mapped to their `OUT` row), `Punct` (48, maximal munch)
- [x] Token vocabulary kept in sync with `docs/grammar.md` and `docs/c-subset.md` by tests
- [x] Documented: [docs/tokens.md](docs/tokens.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub (requires push)
- [ ] Maintainer approval

## Sprint 00-04 acceptance criteria
- [x] `lex()` / `Lexer`: text -> tokens, ending in exactly one `Eof`; spans are in order, non-overlapping and on character boundaries
- [x] LEX-01 identifiers and keywords, LEX-02 integer constants, LEX-03 character and string literals, LEX-04 punctuators (maximal munch), LEX-05 comments and line splicing: marked DONE in [docs/c-subset.md](docs/c-subset.md)
- [x] Literal decoders (`yek_lexer::literal`): integer value/radix/suffix, `char` value (signed), string bytes
- [x] Lexical errors recover and continue; unsupported constructs (floating constants LEX-09, wide/UTF prefixes and non-ASCII LEX-08) say `not supported ... (LEX-xx)`
- [x] Tests: unit, behaviour tests, an exhaustive short-string sweep and a seeded random sweep checking invariants
- [x] Documented: [docs/lexer.md](docs/lexer.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub (requires push)
- [ ] Maintainer approval
- Not in this sprint: string concatenation (LEX-06, sprint 28), `#include`/macros (Sprint 00-30).

## Sprint 00-05 acceptance criteria
- [x] `SourceFile`: offset -> 1-based line/column (characters), line text, `\r\n` handled, out-of-range clamped
- [x] `Severity`, `Diagnostic` (code, message, primary span and label, secondary labels, notes, helps), `DiagnosticSink` with counts and summary
- [x] rustc-style renderer with source excerpt and underlines; tabs, non-ASCII text, zero-width and out-of-range spans handled; optional ANSI colour
- [x] Every `LexErrorKind` has a stable code (`E0101`..`E0115`) and converts to `Diagnostic`
- [x] `yekc <file.c>` reads, lexes and prints lexical errors with line/column and excerpt; exit code 1 on errors or unreadable input
- [x] Documented: [docs/diagnostics.md](docs/diagnostics.md) (model, output format, exit codes, code registry); a test keeps the registry in sync with the lexer
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: warnings emitted by any stage, multi-file source map (Sprint 00-30), colour auto-detection, `-Werror`, JSON output.

## Sprint 00-06 acceptance criteria
- [x] `yek-ast`: `TranslationUnit`, `ExternalDecl`, `Expr`/`ExprKind` (all expression forms of the grammar), `Stmt`/`StmtKind`, `Block`, `Declaration`, `DeclSpecs`, `Declarator`, `AbstractDeclarator`, `StructSpec`, `EnumSpec`, `TypeName`, `Initializer`, `FunctionDef`
- [x] Every node carries a `Span`; literals are decoded; specifiers are kept as written
- [x] `UnaryOp`, `BinaryOp`, `AssignOp` with source spelling; `BinaryOp::precedence()` checked against the table in docs/grammar.md
- [x] `Visitor` with `walk_*` functions; `dump_*` S-expression printer
- [x] Tests: hand-built trees for every node kind, dump format, visitor coverage, grammar-table consistency
- [x] Documented: [docs/ast.md](docs/ast.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: the parser (Sprints 07-11), types and symbols (Sprints 12-17), node ids, mutable visitor.

## Sprint 00-07 acceptance criteria
- [x] `yek-parser`: `Parser`, `parse_expression`, `parse_assignment_expression`; precedence climbing driven by `BinaryOp::precedence()`
- [x] EXPR-01 .. EXPR-08 marked DONE in [docs/c-subset.md](docs/c-subset.md): primaries, unary `+ - ! ~`, prefix/postfix `++ --`, all binary operators, `?:`, assignment and compound assignment, comma
- [x] Assignment checks its left side is a `unary_expr` (grammar ambiguity 4); `a + b = c` is rejected (E0203)
- [x] Lexical errors are reported once, first; a syntax error ends the expression (no partial tree)
- [x] Constructs of later sprints (call, `[]`, `.`/`->`, `&`, `*`, cast, `sizeof`, adjacent strings) give E0202 naming the feature row and sprint
- [x] Codes E0201..E0204 registered in [docs/diagnostics.md](docs/diagnostics.md) (a test keeps them in sync)
- [x] Tests: precedence, associativity, every operator, spans, errors, deep nesting, a seeded sweep of 20,000 random token sequences
- [x] Documented: [docs/parser.md](docs/parser.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: declarations, statements, functions (Sprints 08-11); typedef-name disambiguation of casts (needs the symbol table); wiring the parser into `yekc` (needs a file-level parser).

## Sprint 00-08 acceptance criteria
- [x] `yek-parser`: `parse_declaration`, `parse_declarations` (with recovery to `;`), `Parser::parse_declaration`, `starts_declaration`, `recover_to_semicolon`
- [x] DECL-01 marked DONE in [docs/c-subset.md](docs/c-subset.md): specifiers, several declarators, scalar initializers, `const`
- [x] Specifiers are kept as written; combinations are validated by sema (Sprint 14)
- [x] Constructs of later sprints (pointers, arrays, function declarators, brace initializers, `struct`/`enum`/`typedef`, `static`/`extern`) give E0202 naming the feature row and sprint
- [x] Keywords outside the subset (`float`, `union`, `volatile`, `register`, ...) give E0205; a missing type specifier gives E0206; both registered in [docs/diagnostics.md](docs/diagnostics.md)
- [x] Tests: forms, spans, every error path, recovery, 500 declarators, a seeded sweep of 20,000 inputs
- [x] Documented: [docs/parser.md](docs/parser.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: function definitions and prototypes (Sprint 11), statements (09), pointer/array/struct declarators (28-29), typedef-name recognition (needs the symbol table), a file-level parser and wiring into `yekc`.

## Sprint 00-09 acceptance criteria
- [x] `yek-parser`: `parse_statement`, `parse_block_items` (with recovery), `Parser::parse_statement`, `parse_compound_statement`, `parse_block_item`, `recover_in_block`
- [x] STMT-01 (expression and null statements), STMT-02 (compound statements mixing declarations and statements), STMT-03 (`if`/`else`) marked DONE in [docs/c-subset.md](docs/c-subset.md)
- [x] A dangling `else` binds to the nearest `if`
- [x] Loops, `break`/`continue` (Sprint 10) and `return` (Sprint 11) give E0202 naming the feature row and sprint
- [x] `switch`/`case`/`default`, `goto` and labels give E0207; registered in [docs/diagnostics.md](docs/diagnostics.md)
- [x] Recovery per block item: several errors per run, no cascades after a failed nested block, always terminates
- [x] Tests: forms, dangling else, spans, every error path, recovery, 200-deep nesting, 2,000-item block, a seeded sweep of 20,000 inputs
- [x] Documented: [docs/parser.md](docs/parser.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: `while`/`do`/`for`/`break`/`continue` (Sprint 10), `return`, function definitions and prototypes (Sprint 11), typedef-name declarations inside blocks (needs the symbol table), a file-level parser and wiring into `yekc`.

## Sprint 00-10 acceptance criteria
- [x] `yek-parser`: `while`, `do ... while` and `for` (expression, declaration or empty first clause; every clause optional) added to the statement parser; no new public entry points, `parse_statement` and `parse_block_items` accept them
- [x] STMT-04 (`while`, `do ... while`), STMT-05 (`for`, including a declaration in the first clause), STMT-06 (`break`, `continue`) marked DONE in [docs/c-subset.md](docs/c-subset.md)
- [x] A loop body is a statement: a declaration as the body (`while (x) int y;`) is an error, a dangling `else` still binds to the nearest `if`
- [x] `break`/`continue` are accepted anywhere by the parser; checking that they sit inside a loop is left to semantic analysis (Sprint 16)
- [x] `return` still gives E0202 (Sprint 11), also inside loop bodies; constructs of later sprints inside `for` clauses (`static`, pointers, ...) give E0202
- [x] Recovery: a loop whose block body failed has already resynchronised, so the rest of the loop is not reported again; always terminates
- [x] No new diagnostic codes (E0201/E0202 only); messages name the missing piece (`expected `;` after `break``, `expected `while` after the body of `do``)
- [x] Tests: every loop form, nesting, spans of all clauses, every error path, recovery, 200-deep nesting of each loop kind, the 20,000-input seeded sweep extended with loop tokens
- [x] Documented: [docs/parser.md](docs/parser.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: `return`, function definitions and prototypes (Sprint 11), checking `break`/`continue` placement (Sprint 16), typedef-name declarations in `for` initialisers (needs the symbol table), a file-level parser and wiring into `yekc`.

## Sprint 00-11 acceptance criteria
- [x] `yek-parser`: function calls (`f(a, b)`, chained, any callee expression), `return [expression];`, function declarators with parameter lists (`(void)`, `()`, named and unnamed parameters, `, ...`), function definitions
- [x] New entry points: `parse_translation_unit` (whole file, with recovery), `Parser::parse_external_declaration`, `recover_top_level`
- [x] DECL-02 (function definitions, recursion), DECL-03 (prototypes, `(void)`), STMT-07 (`return`), EXPR-09 (function call) marked DONE in [docs/c-subset.md](docs/c-subset.md)
- [x] A body after `name(params)` makes a definition; a body after anything else is a syntax error; K&R definitions and implicit `int` are rejected (DECL-09)
- [x] Pointer, array, `static`/`extern`, `struct` parameters and declarators still give E0202 naming the feature row and sprint
- [x] Recovery at file level: after an error the parser skips to the next `;` outside braces or past the closing `}` of a body; errors inside a body are reported once each and the next function is still parsed; always terminates
- [x] `yekc <file.c>` now parses the file and prints syntax errors with line/column and excerpt (exit code 1); a valid file reaches the "not implemented" stage (exit code 3)
- [x] No new diagnostic codes (E0201/E0202 only)
- [x] Tests: calls (nesting, spans, errors), prototypes (shape, spans, errors), `return`, whole files, recovery, 1,000 functions, a seeded sweep of 20,000 inputs, CLI tests
- [x] Documented: [docs/parser.md](docs/parser.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: pointer/array declarators and parameters (Sprint 28), `static`/`extern`/`struct`/`enum`/`typedef` (Sprint 29), file-scope variable semantics (DECL-04, Sprint 29), checking calls, `return` types and `break` placement (Sprints 15-16), typedef-name recognition (needs the symbol table).

## Sprint 00-12 acceptance criteria
- [x] `yek-sema::symbol`: `SymbolTable` with `SymbolId`/`ScopeId` arenas, a scope tree (`File`, `Function`, `Prototype`, `Block`, `For`), `push_scope`/`pop_scope` (popped scopes are kept), `insert` (reports a name already declared in the current scope), `add_declaration`, `define`, `lookup` (innermost wins), `lookup_from`, `lookup_in`, `lookup_current`, `ancestors`, `dump`
- [x] C name spaces (ISO C17 6.2.3): ordinary identifiers and `struct`/`enum` tags never collide; symbol kinds `Function`, `Variable`, `Parameter`, `Typedef`, `EnumConstant`, `StructTag`, `EnumTag`
- [x] The table is policy-free: it records declarations and definitions, the passes decide what is legal
- [x] `yek-sema::collect` (`collect_file_scope`, `analyze`): enters every function, prototype and file-scope variable; prototypes may repeat, tentative definitions are allowed, a second body or initializer is E0301, a name used as two kinds of symbol is E0302; the table is filled even when there are errors
- [x] `yekc <file.c>` runs the pass after a successful parse and prints its errors (exit code 1); a valid file still reaches the "not implemented" stage (exit code 3)
- [x] Codes E0301, E0302 registered in [docs/diagnostics.md](docs/diagnostics.md) (a test keeps them in sync)
- [x] Tests: table API, name spaces, shadowing, sibling scopes, 2,000-deep nesting, 10,000 names, a seeded model check of 200x200 random operations; the pass on parsed files (spans, messages, pinned rendering, 1,000 functions, a seeded model check of 500 random files); CLI tests
- [x] Documented: [docs/sema.md](docs/sema.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- No `docs/c-subset.md` row changes status: the symbol table is infrastructure; feature rows become DONE when they work end to end.
- Not in this sprint: block, parameter and `for` scopes and resolving identifiers in expressions (undeclared names, duplicate parameters and locals: Sprint 13), types and checking that declarations agree on them (Sprints 14-16), tags and enumeration constants (Sprint 29), typedef-name feedback into the parser (grammar ambiguity 1; needs block scopes, Sprint 13 at the earliest), linkage (`static`/`extern`, Sprint 29).

## Sprint 00-13 acceptance criteria
- [x] `yek-sema::resolve` replaces the file-scope-only pass (`collect_file_scope` is gone; `analyze` is the entry point): one walk in source order declares every name and binds every identifier in an expression
- [x] Scopes opened: `Function` (parameters and the outermost body block share it), `Prototype`, `Block`, `For` (only when the first clause is a declaration)
- [x] A name is visible from the end of its declarator (`int x = x;` is the new `x`); inner declarations shadow outer ones; functions must be declared before they are called
- [x] A local or parameter declared twice in one scope is E0303; an undeclared name is E0304, reported once per name in each function; local variable vs local prototype, and block-scope prototype vs file-scope variable (in either order), are E0302
- [x] `Analysis::names` / `symbol_at`: identifier span -> `SymbolId`, for declarations and uses
- [x] Codes E0303, E0304 registered in [docs/diagnostics.md](docs/diagnostics.md) (a test keeps them in sync)
- [x] Tests: pinned scope tree, shadowing, visibility, every statement and expression position, each error path, pinned rendering, a 2,000-operator chain, a seeded model check of 500 random programs; CLI test
- [x] Documented: [docs/sema.md](docs/sema.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- No `docs/c-subset.md` row changes status: scope management is infrastructure.
- Not in this sprint: types (Sprint 14), unnamed parameters in a definition and `break`/`return` placement (Sprint 16), tags and enumeration constants (Sprint 29), typedef-name feedback into the parser (moved to Sprint 29: `typedef` does not parse before then), linkage (Sprint 29).

## Sprint 00-14 acceptance criteria
- [x] `yek-sema::types`: `TypeTable` with interned types (`void`, the 12 integer types, function types), `QualType` (`const`), C spelling of every type
- [x] `DataModel` (`Lp64`, `Llp64`): size and value range of every integer type as fixed in [docs/c-subset.md](docs/c-subset.md) section 3; `int_literal_type` chooses the type of an integer constant (ISO C17 6.4.4.1p5)
- [x] Type specifiers are validated in any order (6.7.2p2); an invalid combination is E0305, reported once per declaration
- [x] Every function, variable and parameter gets its type: `Analysis::types`, `symbol_types`, `type_of`
- [x] `void` objects (E0306), initialized functions (E0307) and functions returning functions (E0308) are rejected
- [x] All declarations of a function or file-scope variable must agree on the type, block-scope prototypes included (E0309)
- [x] `const` is enforced on assignment, compound assignment, `++` and `--` (E0310)
- [x] TYPE-01 .. TYPE-05 marked DONE in [docs/c-subset.md](docs/c-subset.md) in the sense of the earlier sprints: the front end implements them; no code is generated yet
- [x] Codes E0305..E0310 registered in [docs/diagnostics.md](docs/diagnostics.md) (a test keeps them in sync)
- [x] Tests: all 37,448 specifier sequences of length 1-5, layout and constant tables for both data models, types of every kind of symbol, each error path, no double reports, pinned rendering; CLI test
- [x] Documented: [docs/sema.md](docs/sema.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: types of expressions, conversions, lvalues, calls, choosing the data model from the target (Sprint 15); `return` types, `main`'s signature, unnamed parameters in a definition (Sprint 16); pointers and arrays (Sprint 28); `struct`, `enum`, `typedef`, storage classes (Sprint 29).

## Sprint 00-15 acceptance criteria
- [x] `yek-parser`: casts `(type)expr`, `sizeof expr`, `sizeof(type)` (EXPR-10); compound literals are E0208 (DECL-10); pointer and array type names still give E0202 (Sprint 28)
- [x] `yek-sema::check`: the type of every expression, `Analysis::expr_types` / `expr_type(span)`
- [x] Integer promotions and usual arithmetic conversions (EXPR-11): `IntType::promoted`, `common`, `convert`, for both data models
- [x] `analyze` takes the `DataModel`; the driver passes `DataModel::host()`
- [x] Checked: lvalues (E0310, E0311), constants that fit no type (E0312), `void` and functions used as values (E0313, E0314), callee and argument count (E0315, E0316), `sizeof` (E0317), controlling expressions and initializers
- [x] `yek-sema::consteval` (EXPR-14): `Analysis::eval_constant`; file-scope initializers must be constant (E0318), undefined behaviour in them is an error (E0319)
- [x] String literals are rejected until array types exist (E0320, Sprint 28)
- [x] EXPR-10, EXPR-11, EXPR-14 marked DONE in [docs/c-subset.md](docs/c-subset.md) (front end only, as for the earlier rows)
- [x] Codes E0208, E0311..E0320 registered in [docs/diagnostics.md](docs/diagnostics.md) (a test keeps the sema codes in sync)
- [x] Tests: types of every expression form in both data models, properties of the conversions for all 144 type pairs, each error path, no follow-up errors, constant values and errors, pinned rendering, 2,000-operator chains; CLI test
- [x] Documented: [docs/sema.md](docs/sema.md), [docs/parser.md](docs/parser.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- Not in this sprint: `return` against the function's type, `break`/`continue` placement, unnamed parameters in a definition, `main` (Sprint 16); warnings (Sprint 17); casts to typedef names (Sprint 29); constant expressions in array sizes, enumerators and `#if` (Sprints 28-30, which use `eval_constant` or the same rules).

## Sprint 00-16 acceptance criteria
- [x] `return`: a value is required in a function that returns one (E0322) and forbidden in a `void` function, even one of type `void` (E0321); the value must be usable (E0313, E0314)
- [x] `break` and `continue` only inside a loop (E0323)
- [x] A function definition names all its parameters (E0324)
- [x] `main` is `int main(void)` (E0325); the form with `argv` follows with pointers (Sprint 28)
- [x] Codes E0321..E0325 registered in [docs/diagnostics.md](docs/diagnostics.md) (a test keeps them in sync)
- [x] Tests: every rule in every loop and nesting form, return values of every type, no follow-up errors after an invalid return type or conflicting declaration, pinned rendering; CLI test
- [x] Documented: [docs/sema.md](docs/sema.md)
- [x] Verified locally: fmt, clippy, tests
- [ ] CI verified on GitHub
- [ ] Maintainer approval
- No `docs/c-subset.md` row changes status: DECL-02, STMT-06 and STMT-07 were already DONE.
- Not in this sprint: warnings, such as a function that can end without returning its value, unused names or unreachable code (Sprint 17); a missing `main` (a link error, Sprint 27); `main(int, char **)` (Sprint 28).

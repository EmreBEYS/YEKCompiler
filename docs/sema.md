# Semantic analysis

`yek-sema` turns the AST of [ast.md](ast.md) into symbol and type information (Sprints 00-12 .. 00-17).
Done so far: the **symbol table** (00-12) and **scope management** (00-13). The crate depends on `yek-ast` and
`yek-diagnostics` only; its tests also use `yek-parser` (a dev-dependency) to build input trees from real source.

## API
| Item | Purpose |
|---|---|
| `analyze(&TranslationUnit) -> Analysis` | entry point called by the driver |
| `Analysis { symbols, names, diagnostics }` | the table (filled as far as possible even with errors), the symbol of each identifier occurrence, and the errors in source order |
| `Analysis::symbol_at(span)` | the symbol named by the identifier written at `span` |
| `SymbolTable` | symbols and the scope tree; see below |
| `Symbol { name, kind, scope, declarations, definition }` | one entity; `declarations` are the name spans of every declaration, `definition` the name span of the body or initialized declaration |
| `SymbolKind` | `Function`, `Variable`, `Parameter`, `Typedef`, `EnumConstant`, `StructTag`, `EnumTag` |
| `Namespace` | `Ordinary` (everything but tags) and `Tag` (`struct`/`enum` tags), ISO C17 6.2.3 |
| `Scope { kind, parent, span, children, symbols }`, `ScopeKind` | `File`, `Function` (parameters and the outermost body block share it), `Prototype`, `Block`, `For` |

## Symbol table
- **Arenas.** Symbols and scopes are stored in vectors and named by `SymbolId` / `ScopeId`; `ScopeId::FILE` is the root.
  Later stages (types, Sprint 00-14) keep side tables keyed by these ids; the AST is not modified.
- **Scope tree.** `push_scope(kind, span)` opens a child of the current scope and makes it current; `pop_scope()`
  returns to the parent. Popped scopes are kept with their symbols, so `lookup_from(scope, ..)` still answers
  "what did this name mean there" after the walk. There is exactly one file scope and it cannot be popped.
- **Lookup.** `lookup(name, ns)` searches the current scope and then its ancestors: the innermost declaration wins
  (shadowing). `lookup_in` / `lookup_current` search one scope only (used for redeclaration checks). Each scope holds a
  hash map, so a lookup costs one probe per enclosing scope.
- **Name spaces.** A struct tag and a variable may share a spelling; struct and enum tags share the tag name space;
  enumeration constants and typedef names are ordinary identifiers. Struct members belong to their struct
  (Sprint 00-29); labels are outside the subset (STMT-09).
- **Policy-free.** `insert` fails with `AlreadyDeclared(existing)` if the name is already in the current scope and
  name space, and changes nothing; the caller decides whether that is a legal redeclaration (`add_declaration`) or an
  error. `define` refuses a second definition and returns the first. The C rules live in the passes.
- `dump()` prints the tree for tests and debugging (format not stable):
```text
scope 0 file 0..50
  function f decl 4..5,14..15 def 14..15
  scope 1 function 15..50
    parameter n decl 20..21
```

## Declaring and resolving names (Sprints 00-12, 00-13)
`resolve` walks the file once, in source order. It enters every declared name in its scope and binds every identifier
in an expression to the innermost declaration visible at that point (ISO C17 6.2.1).

| Construct | Scope |
|---|---|
| function definition | one `Function` scope for the parameters **and** the outermost block of the body |
| parameter list of a prototype | `Prototype` |
| any other `{ ... }` | `Block` |
| `for (int i = 0; ...) body` | `For`, around the clauses and the body; a `{}` body is a `Block` inside it. No scope if the first clause is not a declaration |

ISO C also makes every `if`/loop statement and its substatements blocks. Nothing in the subset can declare a name
there without braces, so those scopes are not opened.

A name is visible from the end of its declarator: `int x = x;` refers to the new `x`, `int a = b, b;` does not see
`b`, and a function must be declared before the call. The kind comes from the declarator: a `(...)` suffix makes a
function, `typedef` a typedef name, anything else a variable.

| Situation | Result |
|---|---|
| `int f(int); int f(int a); int f(int b) {...}` | one function symbol, three declarations, defined by the body |
| file scope `int x; int x;` / `int x; int x = 1;` | one variable (tentative definitions, ISO C17 6.9.2) |
| second body of `f`, second file-scope `int x = ...` | **E0301** `redefinition of function `f`` / `redefinition of variable `x`` |
| `int x; int x(void);`, `int f(void); int f;` in one scope | **E0302** ``x` redeclared as a different kind of symbol`` |
| `int x;` at file scope and `int x(void);` in a block, in either order | **E0302**: a block-scope prototype has external linkage |
| `{ int x; int x; }`, `int f(int a, int a)`, `int f(int a) { int a; }` | **E0303** ``x` is already declared in this scope`` |
| a name with no visible declaration | **E0304** `use of undeclared identifier `x`` / `call to undeclared function `f``; once per name in each function |
| `typedef int T; typedef int T;` | allowed (C11); only reachable from hand-built trees until `typedef` parses (Sprint 00-29) |

E0301..E0303 carry a secondary label on the earlier declaration. A declaration that caused an error is not recorded and
the symbol keeps its first kind and definition (exception: a file-scope variable that clashes with an earlier
block-scope prototype is entered, so that its uses do not cause more errors). Analysis runs only on a file that
parsed without errors, because the parser returns no partial tree.

**Occurrences.** The AST has no node ids, so `Analysis::names` maps the *span* of each identifier (declarator, parameter
name or use) to its symbol. Every identifier of a file has its own source text, so spans are unique; the preprocessor
(Sprint 00-30) must preserve that or replace the key.

## Errors
| Code | When |
|---|---|
| E0301 | a second definition of a function or file-scope variable |
| E0302 | a name redeclared as a different kind of symbol |
| E0303 | a local variable or parameter declared twice in one scope |
| E0304 | an identifier with no visible declaration |

## Not here (next sprints)
- Types (00-14): whether declarations agree on their types (`int f(void);` then `long f(void) {...}`).
- Type checking (00-15); function semantics (00-16): `return` types, `break` placement, unnamed parameters in a
  definition, `main`'s signature.
- Tags, enumeration constants, `typedef`, linkage (`static`/`extern`) and typedef-name feedback to the parser (grammar
  ambiguity 1): Sprint 00-29, when those declarations parse.

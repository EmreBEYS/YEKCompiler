# Semantic analysis

`yek-sema` turns the AST of [ast.md](ast.md) into symbol and type information (Sprints 00-12 .. 00-17).
Sprint 00-12 delivered the **symbol table** and the **file-scope pass**. The crate depends on `yek-ast` and
`yek-diagnostics` only; its tests also use `yek-parser` (a dev-dependency) to build input trees from real source.

## API
| Item | Purpose |
|---|---|
| `analyze(&TranslationUnit) -> Analysis` | entry point called by the driver; in Sprint 00-12 it runs `collect_file_scope` |
| `collect_file_scope(&TranslationUnit) -> Analysis` | enters every top-level name, reports E0301/E0302 |
| `Analysis { symbols, diagnostics }` | the table (filled as far as possible even with errors) and the errors, in source order |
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

## File-scope pass (Sprint 00-12)
Every function definition, prototype and file-scope variable declarator is entered in the file scope, in source
order. The kind comes from the declarator: a `(...)` suffix makes a function, `typedef` a typedef name, anything else a
variable.

| Situation | Result |
|---|---|
| `int f(int); int f(int a); int f(int b) {...}` | one function symbol, three declarations, defined by the body |
| `int x; int x;` / `int x; int x = 1;` | one variable (tentative definitions, ISO C17 6.9.2) |
| second body of `f`, second `int x = ...` | **E0301** `redefinition of function `f`` / `redefinition of variable `x``, secondary label on the first definition |
| `int x; int x(void);`, `int f(void); int f;` | **E0302** ``x` redeclared as a different kind of symbol``, secondary label on the first declaration |
| `typedef int T; typedef int T;` | allowed (C11); only reachable from hand-built trees until `typedef` parses (Sprint 00-29) |

A declaration that caused an error is not recorded; the symbol keeps its first kind and definition. Analysis runs only
on a file that parsed without errors, because the parser returns no partial tree.

Not checked yet: whether the declarations agree on their types (`int f(void);` then `long f(void) {...}`; Sprints
00-14/00-16), `main`'s signature (Sprint 00-16), linkage (`static`/`extern`, Sprint 00-29).

## Errors
| Code | When |
|---|---|
| E0301 | a second definition of a file-scope function or variable |
| E0302 | a name redeclared as a different kind of symbol |

## Not here (next sprints)
- **Sprint 00-13, scope management:** walking function bodies with the `Function`, `Block`, `For` and `Prototype`
  scopes; parameters and locals; duplicate names in one block or parameter list; resolving identifiers in expressions
  (undeclared names); shadowing. The `ScopeKind`s and `Parameter` kind already exist for it.
- Typedef-name feedback to the parser (grammar ambiguity 1) needs block scopes and `typedef` parsing.
- Types (00-14), type checking (00-15), function semantics such as `return` types and `break` placement (00-16).

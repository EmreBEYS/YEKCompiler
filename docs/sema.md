# Semantic analysis

`yek-sema` turns the AST of [ast.md](ast.md) into symbol and type information (Sprints 00-12 .. 00-17).
Done so far: the **symbol table** (00-12), **scope management** (00-13),
the **type system** (00-14), **type checking** (00-15)
and **function semantics** (00-16). The crate depends on `yek-ast` and
`yek-diagnostics` only; its tests also use `yek-parser` (a dev-dependency) to build input trees from real source.

## API
| Item | Purpose |
|---|---|
| `analyze(&TranslationUnit, DataModel) -> Analysis` | entry point called by the driver |
| `Analysis { symbols, names, types, symbol_types, model, expr_types, diagnostics }` | the table (filled as far as possible even with errors), the symbol of each identifier occurrence, the types, the type of each symbol, the data model, the type of each expression, and the errors in source order |
| `Analysis::symbol_at(span)` | the symbol named by the identifier written at `span` |
| `Analysis::type_of(symbol)` | its `QualType`; `None` if its declaration has no valid type |
| `Analysis::expr_type(span)` | the type of the expression, or of the type name in a cast or `sizeof`, written at `span` |
| `Analysis::eval_constant(&Expr) -> Result<i128, ConstError>` | the value of an integer constant expression |
| `TypeTable`, `TypeId`, `QualType`, `Type`, `FunctionType`, `IntType` | the types; see below |
| `DataModel`, `int_literal_type(&IntLit, DataModel)` | integer sizes of a target; the type of an integer constant |
| `SymbolTable` | symbols and the scope tree; see below |
| `Symbol { name, kind, scope, declarations, definition }` | one entity; `declarations` are the name spans of every declaration, `definition` the name span of the body or initialized declaration |
| `SymbolKind` | `Function`, `Variable`, `Parameter`, `Typedef`, `EnumConstant`, `StructTag`, `EnumTag` |
| `Namespace` | `Ordinary` (everything but tags) and `Tag` (`struct`/`enum` tags), ISO C17 6.2.3 |
| `Scope { kind, parent, span, children, symbols }`, `ScopeKind` | `File`, `Function` (parameters and the outermost body block share it), `Prototype`, `Block`, `For` |

## Symbol table
- **Arenas.** Symbols and scopes are stored in vectors and named by `SymbolId` / `ScopeId`; `ScopeId::FILE` is the root.
  Later stages (types) keep side tables keyed by these ids; the AST is not modified.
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

## Types (Sprint 00-14)
- **Interned.** `TypeTable` stores each distinct type once, so two types are the same exactly when their `TypeId`s are
  equal. `QualType` is a `TypeId` plus `const`.
- **Kinds.** `void`, the 12 integer types and function types. `char`, `signed char` and `unsigned char` are three
  types; `int` and `long` differ even where both have 32 bits. Pointers and arrays arrive in Sprint 00-28, structs and
  enums in 00-29; until then the parser rejects them.
- **Layout.** Sizes and value ranges take a `DataModel` argument (`Lp64`: Linux and macOS, `Llp64`: Windows; see
  [c-subset.md](c-subset.md), section 3). The driver passes `DataModel::host()`.
- **Function types.** Top-level qualifiers of parameters and of the return type are not part of the type
  (ISO C17 6.7.6.3p5, p15); the parameter's own symbol keeps its `const`. `()` means `(void)` (DECL-09), so
  `int f(); int f(int a) {...}` is E0309 with a note, although C17 accepts it.

| Situation | Result |
|---|---|
| `long unsigned int`, `int const long` | valid: the order of specifiers does not matter |
| `short char`, `long long long`, `signed unsigned`, `int int` | **E0305** |
| `void x;`, `int f(void a)`, `int f(int, void)`, `int f(const void)` | **E0306** |
| `int f(void) = 1;` | **E0307** |
| `int f(void)(int);` | **E0308** |
| `int f(int); long f(int);`, `int x; const int x;` | **E0309**, also when one of them is a block-scope prototype |
| `const int x = 1; x = 2;`, `(x) += 1`, `x++` | **E0310** |

E0310 is reported by type checking, below. After E0305, E0306 or E0308 the symbol has no type, and nothing that depends on it is reported. After E0309 it keeps
its first type.

## Type checking (Sprint 00-15)
`check` runs after `resolve` and gives every expression a type, stored in `expr_types` by span (an expression always
covers more text than its operands, so spans are unique). The stored type is the one *before* the conversions its
context applies; lowering derives those from the operand types with the same functions:

- `IntType::promoted`: integer promotion (ISO C17 6.3.1.1). Every type below `int` becomes `int`.
- `IntType::common`: usual arithmetic conversions (6.3.1.8). `long + unsigned` is `long` on LP64 but `unsigned long` on
  LLP64, where `long` cannot hold every `unsigned`.
- `IntType::convert`: the value after a conversion.

| Expression | Type |
|---|---|
| `+ - ~` | promoted operand |
| `* / % + - & ^ \|` | common type |
| `<< >>` | promoted **left** operand |
| `! && \|\| < > <= >= == !=` | `int` |
| `= += ...`, `++ --` | the object's type, without `const` |
| `c ? a : b` | common type, or `void` if both are `void` |
| `sizeof` | `size_t`: `unsigned long` (LP64), `unsigned long long` (LLP64) |
| call | the return type |

Any integer type converts implicitly to any other, so assignments, arguments and initializers only need *a value*.
`void` is not one (E0313), nor is a function name, which would be a function pointer (E0314). Both may stand where the
value is ignored: `v();`, `(void)f;`, `v(), 1`. An expression with an error has no type, and nothing is reported
about the expressions around it.

**Constant expressions** (EXPR-14). `eval_constant` accepts integer and character constants, `sizeof`, casts, and the
operators other than assignment, `++`/`--`, calls and the comma. A `const` variable is not a constant. All operands must
be constant, but only evaluated ones must be defined: `1 || 1 / 0` is 1, `1 || x` is an error. C17 6.6p3 would also
allow the excluded operators in operands that are not evaluated; yekc does not. File-scope initializers must be
constant (E0318), and undefined behaviour in them is E0319; elsewhere it is not diagnosed.

## Functions (Sprint 00-16)
Checked by `check` together with the expressions of the body:

| Situation | Result |
|---|---|
| `return 1;` in a `void` function; also `return v();` with a `void` call (ISO C17 6.8.6.4p1) | **E0321** |
| `return;` in a function that returns a value | **E0322** |
| `return v();` in a function that returns a value | **E0313**, as for any value |
| `break;` or `continue;` outside `while`, `do` and `for` | **E0323** |
| `int f(int) { ... }` | **E0324**, once per unnamed parameter; prototypes may omit names |
| `void main(void)`, `int main(int)` | **E0325**, at the first declaration of `main` |

The returned value converts to the return type like an assignment. The return type is the one the definition spells, so
a conflict with a prototype (E0309) does not cause errors in the body.

Reaching the closing `}` of a function that returns a value is not an error: the behaviour is undefined only if the
caller uses the value (6.9.1p12), and `main` returns 0 (5.1.2.2.3). Lowering (Sprint 00-19) must handle both. A file
without `main` is fine; the linker needs it, not the compiler.

## Errors
| Code | When |
|---|---|
| E0301 | a second definition of a function or file-scope variable |
| E0302 | a name redeclared as a different kind of symbol |
| E0303 | a local variable or parameter declared twice in one scope |
| E0304 | an identifier with no visible declaration |
| E0305 | type specifiers that do not name a type |
| E0306 | a variable or parameter of type `void` |
| E0307 | an initialized function declarator |
| E0308 | a function returning a function |
| E0309 | declarations that disagree on the type |
| E0310 | modification of a `const` object |
| E0311 | modification of something that is not an object |
| E0312 | an integer constant that fits no type |
| E0313 | a `void` expression used as a value |
| E0314 | a function used as a value |
| E0315 | a call of something that is not a function |
| E0316 | the wrong number of arguments |
| E0317 | `sizeof` of `void` or a function |
| E0318 | a file-scope initializer that is not constant |
| E0319 | undefined behaviour in a constant expression |
| E0320 | a string literal (needs arrays, Sprint 00-28) |
| E0321 | a value returned from a `void` function |
| E0322 | `return` without a value in any other function |
| E0323 | `break` or `continue` outside a loop |
| E0324 | an unnamed parameter in a definition |
| E0325 | `main` with a type other than `int (void)` |

## Not here (next sprints)
- Warnings (00-17), such as a function that can end without returning its value.
- Tags, enumeration constants, `typedef`, linkage (`static`/`extern`) and typedef-name feedback to the parser (grammar
  ambiguity 1): Sprint 00-29, when those declarations parse.

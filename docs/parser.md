# Parser

`yek-parser` turns tokens into the AST of [ast.md](ast.md). Sprint 00-07 delivered the **expression parser**, Sprint 00-08 the **declaration parser**,
Sprint 00-09 the **statement parser**, Sprint 00-10 the **loops**, Sprint 00-11 the **functions** and the file-level parser.

## API
| Item | Purpose |
|---|---|
| `parse_expression(src) -> Parsed<Expr>` | one `expression` (comma allowed) followed by end of input |
| `parse_assignment_expression(src)` | one `assignment_expr` (no top-level comma), e.g. for an initializer or argument |
| `Parser::new(src)` | incremental use by the later parsers: `parse_expression`, `parse_assignment`, `at_eof` |
| `parse_declaration(src) -> Parsed<Declaration>` | one `declaration` followed by end of input |
| `parse_declarations(src) -> Parsed<Vec<Declaration>>` | a sequence of declarations; skips to the next `;` after an error, so several errors are reported |
| `Parser::parse_declaration`, `starts_declaration`, `recover_to_semicolon` | for the statement parser (block items, `for` initialisers) |
| `parse_statement(src) -> Parsed<Stmt>` | one `statement` followed by end of input; errors inside a block are recovered from |
| `parse_block_items(src) -> Parsed<Vec<BlockItem>>` | the items between the braces of a block; skips to the next `;` after an error |
| `Parser::parse_statement`, `parse_compound_statement`, `parse_block_item`, `recover_in_block` | incremental use by the function parser; loops and `return` are reached through `parse_statement` |
| `parse_translation_unit(src) -> Parsed<TranslationUnit>` | a whole file: function definitions, prototypes and declarations; recovers after each bad item |
| `Parser::parse_external_declaration`, `recover_top_level` | one top-level item, and the file-level recovery step |
| `Parsed { value, diagnostics }` | `value` is `None` on any error; lexical errors come first, then syntax errors |

## Method
- **Binary operators**: precedence climbing. `binary(min_prec)` parses a unary operand, then folds operators
  while their `BinaryOp::precedence()` is `>= min_prec`; the right operand is parsed at `prec + 1`, which makes every
  level left associative. The numbers are the ones checked against the table in [grammar.md](grammar.md).
- **Conditional** `?:` is right associative; the middle operand is a full `expression`, the last a `conditional_expr`.
- **Assignment** (right associative) parses a `conditional_expr` first and then checks `Expr::is_unary_expr()`
  when it sees an assignment operator (grammar ambiguity 4). So `a + b = c` and `a ? b : c = d` are errors (E0203),
  while `(a) = 1` and `1 = 2` pass: whether the left side is an lvalue is decided by semantic analysis.
- **Comma** builds one `Comma` node with all operands.
- **Unary**: `+ - ! ~ ++ --` are prefix operators; postfix `++ --` bind tighter, so `++x++` is `++(x++)` and
  `a+++b` is `(a++) + b` (maximal munch in the lexer).
- **Casts and `sizeof`** (Sprint 00-15, EXPR-10): `(` followed by a type keyword starts a type name. A cast applies to
  the next `cast_expr`, so `(int)a + b` is `((int)a) + b`; `sizeof (int) * 2` is a product, because `sizeof (type)` is
  complete; `++(int)a` is an error, because `++` takes a `unary_expr`. A cast is never the left side of `=` (E0203).
- Parentheses are kept as `Paren`; every node's span covers its operands and the parentheses it owns.

## Errors
No recovery inside one expression: the first syntax error ends it and no partial tree is returned (statements and
declarations resynchronise at `;` / `}`, see below). A token that the lexer already reported (for example `@`) does
not produce a second diagnostic.

| Code | When |
|---|---|
| E0201 | unexpected token: `expected an expression, found `)``, `expected `)`, found end of input` (with a secondary label on the unclosed `(`), `expected end of expression, found `b`` |
| E0202 | a construct that is in the grammar but implemented by a later sprint |
| E0203 | left side of an assignment is not a `unary_expr` |
| E0204 | a literal that could not be decoded without the lexer having said why (defensive) |
| E0205 | a keyword outside the subset used as a specifier: `` `float` is not supported by yekc (see docs/c-subset.md, TYPE-11) `` |
| E0206 | declaration without a type specifier (`const x;`; implicit `int` is DECL-09) |
| E0208 | a compound literal `(int){1}` (DECL-10) |
| E0207 | statement outside the subset: `` `goto` is not supported by yekc (see docs/c-subset.md, STMT-09) `` |

## Not supported yet (E0202)
| Construct | Row | Sprint |
|---|---|---|
| pointer and array type names, `(int *)p`, `sizeof(int[3])` | TYPE-06/07 | 28 |
| `&x`, `*p`, `a[i]` | EXPR-12 | 28 |
| `.` and `->` | EXPR-13 | 29 |
| adjacent string literals | LEX-06 | 28 |

A cast is detected only when `(` is followed by a type keyword (`int`, `unsigned`, `struct`, `const`, ...). A cast to a
typedef name looks like a parenthesised identifier; telling them apart needs the typedef set, which arrives with
`typedef` in Sprint 29 (grammar ambiguity 1).

## Declarations (Sprint 00-08, DECL-01)
`declaration ::= declaration_specifiers [ init_declarator_list ] ';'`. Accepted now: specifiers `void char short int long
signed unsigned _Bool const` in any order and number (sema validates combinations in Sprint 14), declarators that are a
plain name, and scalar initializers `= assignment_expr` (so a comma separates declarators, never an initializer).
`int;` parses with no declarators. The declaration span ends at the `;`, and the first error ends the declaration.
`starts_declaration()` is true for the keywords that begin specifiers; typedef names are identifiers and cannot be
recognised yet (grammar ambiguity 1), so `T x;` is not seen as a declaration.

| Construct | Row | Sprint |
|---|---|---|
| pointer declarator `*p` | TYPE-06 | 28 |
| array declarator `a[3]` | TYPE-07 | 28 |
| brace initializer `{1, 2}` | DECL-06 | 29 |
| `struct`, `enum`, `typedef` | TYPE-08/09/10 | 29 |
| `static`, `extern` | DECL-05 | 29 |

These give E0202 like the expression constructs above. The AST fields they will fill (`pointers`, `suffixes`) stay empty
until then.

## Statements (Sprint 00-09, STMT-01 .. STMT-03)
`statement ::= compound | expression_statement | selection_statement | ...`. Accepted now: `expr;`, the null statement `;`,
`{ block_item* }` where an item is a declaration (it starts with a specifier keyword, see `starts_declaration`) or a
statement, and `if (expression) statement [else statement]`. `else` binds to the nearest `if` because the inner `if`
parses its own `else` first. A declaration is not a statement: `if (x) int y;` is an error, as in C.

**Recovery.** A compound statement parses every item; after an error it skips to just after the next `;` at the
current brace depth (or stops before the `}` that closes the block) and continues, so one run reports several errors.
A block that had an error yields no tree. A failed nested block has already resynchronised at its own `}`
(`Parser::synced`), so the enclosing block does not skip again and an `else` after a failed `then` block is not reported
as a stray token. Every recovery step consumes at least one token, so the loops terminate.

| Construct | Row | Sprint | Code |
|---|---|---|---|
| `switch`, `case`, `default` | STMT-08 | - | E0207 |
| `goto`, labels `name:` | STMT-09 | - | E0207 |

## Loops (Sprint 00-10, STMT-04 .. STMT-06)
```
while (expression) statement
do statement while (expression);
for ( declaration | [expression] ; [expression] ; [expression] ) statement
break ;   continue ;
```
- The body of a loop is a `statement`, so `while (x) int y;` is an error (a declaration is not a statement); a block body
  may of course contain declarations.
- The first clause of `for` is a declaration (`for (int i = 0, j = 1; ...)`, which consumes its own `;`), an expression
  or empty. The other two clauses may be empty; an empty condition is stored as `None` ("always true"). A comma is
  allowed inside every clause because each is a full `expression`.
- Spans: `while`/`for` run from the keyword to the end of the body, `do` from the keyword to the final `;`, `break` and
  `continue` include the `;`.
- `break` and `continue` are accepted anywhere. Whether they are inside a loop is a semantic check (Sprint 16).
- Recovery works as for `if`: when the body is a block that failed, the block has already resynchronised at its own
  `}`, so the loop is still completed (`do { x +; } while (a);` reports one error, not two).
- A `for` declaration that uses a later-sprint feature (`static`, a pointer declarator, ...) gives E0202 from the
  declaration parser.

## Functions (Sprint 00-11, DECL-02, DECL-03, STMT-07, EXPR-09)
```
call        ::= postfix_expr '(' [ assignment_expr { ',' assignment_expr } ] ')'
return      ::= 'return' [ expression ] ';'
declarator  ::= IDENT { '(' [ parameter { ',' parameter } [ ',' '...' ] ] ')' }
parameter   ::= declaration_specifiers [ IDENT ]
function    ::= declaration_specifiers declarator compound_statement
```
- A call is a postfix operator: `f(1)(2)`, `f(1)++` and `-f(x)` parse as expected. The comma between arguments separates
  them; `f((a, b))` passes the comma operator as one argument. Whether the callee is a function is a semantic check.
- A function declarator is a `(...)` suffix on the name. `f()` is an empty list, `f(void)` one unnamed `void` parameter
  (`ParamList::is_void`). Parameters may be unnamed in prototypes; a definition without names is left to sema.
  `...` needs at least one parameter before it.
- `external_declaration` reads specifiers and the first declarator, then looks at the next token: `{` after exactly
  `name(params)` makes a **function definition**, anything else is the usual declaration (`int f(int), x;` is fine).
  `int x { }` gives `expected `,` or `;``. K&R definitions (`int f(a) int a; {}`) and implicit `int` (`main() {}`) are
  rejected (DECL-09).
- `return` takes an optional full `expression` and is accepted anywhere a statement is; whether its type matches the
  function is checked in Sprints 15-16.
- **File-level recovery** (`recover_top_level`): after an error outside a body the parser skips to just after the next
  `;` at brace depth 0, or just after the `}` that closes the skipped braces (and a `;` right after it, as in
  `struct s {...};`). Errors inside a body are recovered per block item (see Statements), after which the body has
  already resynchronised at its own `}`. Every step consumes at least one token.
- `yekc <file.c>` runs `parse_translation_unit` and renders its diagnostics (lexical first, then syntax).
- Still E0202: pointer/array declarators and parameters (TYPE-06/07), `static`/`extern`/`struct`/`enum`/`typedef`
  (Sprint 29). File-scope variables (DECL-04) parse like any declaration but stay PLANNED until Sprint 29.

Typedef names are identifiers, so `T x;` inside a block is read as an expression statement and fails with `expected `;``
until the symbol table exists (grammar ambiguity 1).

## Tests
`crates/yek-parser/tests/expr.rs`: operator tables, associativity, spans, every error path, deep nesting (200 levels),
a seeded sweep of 20,000 random token sequences (never panics, a failure always has a diagnostic, spans nest).
`crates/yek-parser/tests/decl.rs`: specifier combinations, initializers, spans, every error path and E0202/E0205/E0206,
recovery (`parse_declarations` terminates and reports each bad declaration once), 500 declarators, and a seeded sweep.
`crates/yek-parser/tests/stmt.rs`: every statement form, dangling else, spans, every error path, E0202/E0207, recovery
(no cascades, block boundary kept, termination), 200-deep nesting, a 2,000-item block, and a seeded sweep of 20,000 inputs. Sprint 00-11 adds `return` and `crates/yek-parser/tests/unit.rs` (whole files, definitions,
recovery, 1,000 functions, a seeded sweep). Sprint 00-10 adds every loop form, the spans of all `for` clauses, loop
error messages, recovery inside and after loops, and 200-deep nesting of each loop kind.

# Parser

`yek-parser` turns tokens into the AST of [ast.md](ast.md). Sprint 00-07 delivered the **expression parser**, Sprint 00-08 the **declaration parser**;
statements, loops and functions follow in Sprints 09-11.

## API
| Item | Purpose |
|---|---|
| `parse_expression(src) -> Parsed<Expr>` | one `expression` (comma allowed) followed by end of input |
| `parse_assignment_expression(src)` | one `assignment_expr` (no top-level comma), e.g. for an initializer or argument |
| `Parser::new(src)` | incremental use by the later parsers: `parse_expression`, `parse_assignment`, `at_eof` |
| `parse_declaration(src) -> Parsed<Declaration>` | one `declaration` followed by end of input |
| `parse_declarations(src) -> Parsed<Vec<Declaration>>` | a sequence of declarations; skips to the next `;` after an error, so several errors are reported |
| `Parser::parse_declaration`, `starts_declaration`, `recover_to_semicolon` | for the statement parser (block items, `for` initialisers) |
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
- Parentheses are kept as `Paren`; every node's span covers its operands and the parentheses it owns.

## Errors
No recovery inside one expression: the first syntax error ends it and no partial tree is returned (a statement
parser will resynchronise at `;` / `}` in Sprint 09). A token that the lexer already reported (for example `@`) does
not produce a second diagnostic.

| Code | When |
|---|---|
| E0201 | unexpected token: `expected an expression, found `)``, `expected `)`, found end of input` (with a secondary label on the unclosed `(`), `expected end of expression, found `b`` |
| E0202 | a construct that is in the grammar but implemented by a later sprint |
| E0203 | left side of an assignment is not a `unary_expr` |
| E0204 | a literal that could not be decoded without the lexer having said why (defensive) |
| E0205 | a keyword outside the subset used as a specifier: `` `float` is not supported by yekc (see docs/c-subset.md, TYPE-11) `` |
| E0206 | declaration without a type specifier (`const x;`; implicit `int` is DECL-09) |

## Not supported yet (E0202)
| Construct | Row | Sprint |
|---|---|---|
| function call `f(x)` | EXPR-09 | 11 |
| casts `(T)x`, `sizeof` | EXPR-10 | 15 |
| `&x`, `*p`, `a[i]` | EXPR-12 | 28 |
| `.` and `->` | EXPR-13 | 29 |
| adjacent string literals | LEX-06 | 28 |

A cast is detected only when `(` is followed by a type keyword (`int`, `unsigned`, `struct`, `const`, ...). A cast to a
typedef name looks like a parenthesised identifier; telling them apart needs the typedef set, which arrives with the
symbol table (grammar ambiguity 1).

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
| function declarator `f(void)` | DECL-03 | 11 |
| brace initializer `{1, 2}` | DECL-06 | 29 |
| `struct`, `enum`, `typedef` | TYPE-08/09/10 | 29 |
| `static`, `extern` | DECL-05 | 29 |

These give E0202 like the expression constructs above. The AST fields they will fill (`pointers`, `suffixes`) stay empty
until then.

## Tests
`crates/yek-parser/tests/expr.rs`: operator tables, associativity, spans, every error path, deep nesting (200 levels),
a seeded sweep of 20,000 random token sequences (never panics, a failure always has a diagnostic, spans nest).
`crates/yek-parser/tests/decl.rs`: specifier combinations, initializers, spans, every error path and E0202/E0205/E0206,
recovery (`parse_declarations` terminates and reports each bad declaration once), 500 declarators, and a seeded sweep.

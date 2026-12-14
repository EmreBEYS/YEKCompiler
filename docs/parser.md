# Parser

`yek-parser` turns tokens into the AST of [ast.md](ast.md). Sprint 00-07 delivers the **expression parser**;
declarations, statements, loops and functions follow in Sprints 08-11.

## API
| Item | Purpose |
|---|---|
| `parse_expression(src) -> Parsed<Expr>` | one `expression` (comma allowed) followed by end of input |
| `parse_assignment_expression(src)` | one `assignment_expr` (no top-level comma), e.g. for an initializer or argument |
| `Parser::new(src)` | incremental use by the later parsers: `parse_expression`, `parse_assignment`, `at_eof` |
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

## Tests
`crates/yek-parser/tests/expr.rs`: operator tables, associativity, spans, every error path, deep nesting (200 levels),
a seeded sweep of 20,000 random token sequences (never panics, a failure always has a diagnostic, spans nest).

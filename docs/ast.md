# AST

Implemented in Sprint 00-06 (`yek-ast`). The tree is what the parser (Sprints 07-11) produces and what
semantic analysis (Sprints 12-17) consumes. It mirrors [grammar.md](grammar.md) and holds **syntax only**:
no types, no resolved names. The crate depends only on `yek-diagnostics` (for `Span`).

## Shape
| Module | Types |
|---|---|
| root | `TranslationUnit { items, span }`, `ExternalDecl::{Function, Declaration}`, `Ident { name, span }` |
| `expr` | `Expr { kind, span }`, `ExprKind`, `UnaryOp`, `BinaryOp`, `AssignOp`, `IntLit`, `IntRadix` |
| `stmt` | `Stmt { kind, span }`, `StmtKind`, `ForInit`, `Block`, `BlockItem` |
| `decl` | `Declaration`, `InitDeclarator`, `Initializer`, `DeclSpecs`, `StructSpec`, `EnumSpec`, `Declarator`, `AbstractDeclarator`, `DeclaratorSuffix`, `ParamList`, `Parameter`, `TypeName`, `FunctionDef` |
| `visit` | `Visitor` trait and `walk_*` functions |
| `dump` | `dump_unit`, `dump_expr`, `dump_stmt`, `dump_declaration`, `dump_function` |

## Design decisions
- **Every node has a `Span`**, so any later stage can point at the source. Spans cover the whole node
  (a binary expression spans from its left operand to its right operand).
- **Children are owned** (`Box`/`Vec`); there are no node ids or arena yet. Sema will keep side tables keyed by
  its own symbol/type ids; if node identity is needed it is added then (a non-breaking field).
- **Parentheses are kept** (`ExprKind::Paren`). Dropping them would lose spans and make `(a, b)` indistinguishable
  from `a, b` in argument lists; later stages simply look through `Paren`.
- **Literals are decoded**: `IntLit { value, radix, unsigned, longs }`, `CharLit(i32)` (signed `char`),
  `StringLit(Vec<u8>)` without the terminating NUL. The literal's type is a sema decision.
- **Specifiers are recorded as written**, in source order (`DeclSpecs { storage, types, qualifiers }`).
  `unsigned long` is two entries; `short char` is representable. Validation is Sprint 14.
- **Declarators are flat** (`pointers`, `name`, `suffixes`) because the grammar has no parenthesised declarators.
  `int *a[3]` is `pointers = [*]`, suffixes = `[[3]]`: read as "array of 3 pointer to int".
- **Unsupported syntax has no node.** `switch`, `goto`, labels, unions, designated initializers, compound
  literals are rejected by the parser with the `not supported (ID)` diagnostic (c-subset rule 2).
- **`for` init** is `ForInit::Decl` or `ForInit::Expr(Option<_>)`; a declaration is scoped to the loop.
- **Comma expressions** are one node with at least two operands, not nested binary nodes.
- `x++`/`x--` and `++x`/`--x` are distinct `UnaryOp` values (`PostInc`, `PreInc`, ...).

## Helpers for the parser
- `BinaryOp::precedence()`: larger binds tighter (`*` `/` `%` = 10 ... `||` = 1); all are left associative.
  A test keeps these numbers equal to the table in grammar.md.
- `Expr::is_unary_expr()`: the check from grammar ambiguity 4 (left side of an assignment).
- `AssignOp::binary_op()`: `+=` -> `Add`, `=` -> `None`.
- `ParamList::is_void()`, `DeclSpecs::is_const()`, `DeclSpecs::is_typedef()`, `FunctionDef::params()`.

## Text dump
`dump_*` prints a compact S-expression without spans, for golden tests and debugging:
```text
(fn [int] main(void) (block (decl [int] x = (+ (int 1) (* (int 2) (id y)))) (return (id x))))
```
The format is not a stable interchange format and may change between sprints.

## Not here
- The parser (Sprints 07-11) that builds the tree; until then tests build trees by hand.
- Types, symbols, scopes, constant evaluation (Sprints 12-17).
- Mutable visitor / folding (added when a stage needs it).

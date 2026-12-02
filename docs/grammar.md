# Grammar of the YEKCompiler C subset

This is the **syntactic** grammar of the V1 subset in [c-subset.md](c-subset.md), derived from ISO C17
Annex A.2 and reduced to the features marked `IN`. It is the contract for the parser sprints (07-11).
The `docs` integration test checks that every rule referenced is defined and every rule is reachable from
`translation_unit`.

## Notation
- `rule ::= ...` defines a rule. A rule continues on following lines that start with whitespace.
- `'text'` is a literal token (keyword or punctuator). `UPPER_CASE` is a token class produced by the lexer:
  `IDENT`, `INT_CONST`, `CHAR_CONST`, `STRING_LITERAL`.
- `[ x ]` optional, `{ x }` zero or more, `( x )` grouping, `|` alternative.
- Preprocessing directives are handled before parsing and are not part of this grammar.

## Grammar
```ebnf
translation_unit ::= { external_declaration }
external_declaration ::= function_definition | declaration
function_definition ::= declaration_specifiers declarator compound_statement

declaration ::= declaration_specifiers [ init_declarator_list ] ';'
declaration_specifiers ::= specifier { specifier }
specifier ::= storage_class_specifier | type_specifier | type_qualifier
storage_class_specifier ::= 'typedef' | 'extern' | 'static'
type_specifier ::= 'void' | 'char' | 'short' | 'int' | 'long' | 'signed' | 'unsigned' | '_Bool'
    | struct_specifier | enum_specifier | typedef_name
typedef_name ::= IDENT
type_qualifier ::= 'const'

struct_specifier ::= 'struct' IDENT
    | 'struct' [ IDENT ] '{' struct_declaration { struct_declaration } '}'
struct_declaration ::= specifier_qualifier_list declarator { ',' declarator } ';'
specifier_qualifier_list ::= ( type_specifier | type_qualifier ) { type_specifier | type_qualifier }
enum_specifier ::= 'enum' IDENT
    | 'enum' [ IDENT ] '{' enumerator { ',' enumerator } [ ',' ] '}'
enumerator ::= IDENT [ '=' constant_expr ]

init_declarator_list ::= init_declarator { ',' init_declarator }
init_declarator ::= declarator [ '=' initializer ]
declarator ::= [ pointer ] direct_declarator
pointer ::= '*' { type_qualifier } [ pointer ]
direct_declarator ::= IDENT { declarator_suffix }
declarator_suffix ::= '[' [ constant_expr ] ']' | '(' [ parameter_list ] ')'
parameter_list ::= parameter_declaration { ',' parameter_declaration } [ ',' '...' ]
parameter_declaration ::= declaration_specifiers [ declarator | abstract_declarator ]
type_name ::= specifier_qualifier_list [ abstract_declarator ]
abstract_declarator ::= pointer { declarator_suffix } | declarator_suffix { declarator_suffix }
initializer ::= assignment_expr | '{' initializer { ',' initializer } [ ',' ] '}'

statement ::= compound_statement | expression_statement | selection_statement
    | iteration_statement | jump_statement
compound_statement ::= '{' { block_item } '}'
block_item ::= declaration | statement
expression_statement ::= [ expression ] ';'
selection_statement ::= 'if' '(' expression ')' statement [ 'else' statement ]
iteration_statement ::= 'while' '(' expression ')' statement
    | 'do' statement 'while' '(' expression ')' ';'
    | 'for' '(' ( declaration | expression_statement ) [ expression ] ';' [ expression ] ')' statement
jump_statement ::= 'continue' ';' | 'break' ';' | 'return' [ expression ] ';'

expression ::= assignment_expr { ',' assignment_expr }
assignment_expr ::= conditional_expr | unary_expr assignment_operator assignment_expr
assignment_operator ::= '=' | '*=' | '/=' | '%=' | '+=' | '-=' | '<<=' | '>>=' | '&=' | '^=' | '|='
conditional_expr ::= logical_or_expr [ '?' expression ':' conditional_expr ]
constant_expr ::= conditional_expr
logical_or_expr ::= logical_and_expr { '||' logical_and_expr }
logical_and_expr ::= inclusive_or_expr { '&&' inclusive_or_expr }
inclusive_or_expr ::= exclusive_or_expr { '|' exclusive_or_expr }
exclusive_or_expr ::= and_expr { '^' and_expr }
and_expr ::= equality_expr { '&' equality_expr }
equality_expr ::= relational_expr { ( '==' | '!=' ) relational_expr }
relational_expr ::= shift_expr { ( '<' | '>' | '<=' | '>=' ) shift_expr }
shift_expr ::= additive_expr { ( '<<' | '>>' ) additive_expr }
additive_expr ::= multiplicative_expr { ( '+' | '-' ) multiplicative_expr }
multiplicative_expr ::= cast_expr { ( '*' | '/' | '%' ) cast_expr }
cast_expr ::= unary_expr | '(' type_name ')' cast_expr
unary_expr ::= postfix_expr | '++' unary_expr | '--' unary_expr | unary_operator cast_expr
    | 'sizeof' unary_expr | 'sizeof' '(' type_name ')'
unary_operator ::= '&' | '*' | '+' | '-' | '~' | '!'
postfix_expr ::= primary_expr { postfix_suffix }
postfix_suffix ::= '[' expression ']' | '(' [ argument_list ] ')' | '.' IDENT | '->' IDENT | '++' | '--'
argument_list ::= assignment_expr { ',' assignment_expr }
primary_expr ::= IDENT | INT_CONST | CHAR_CONST | string_literal | '(' expression ')'
string_literal ::= STRING_LITERAL { STRING_LITERAL }
```

## Operator precedence (highest first)
| Level | Operators | Associativity |
|---|---|---|
| 1 | postfix `()` `[]` `.` `->` `++` `--` | left |
| 2 | prefix `++` `--`, unary `+ - ! ~ * &`, `sizeof`, casts | right |
| 3 | `* / %` | left |
| 4 | `+ -` | left |
| 5 | `<< >>` | left |
| 6 | `< <= > >=` | left |
| 7 | `== !=` | left |
| 8 | `&` | left |
| 9 | `^` | left |
| 10 | `\|` | left |
| 11 | `&&` | left |
| 12 | `\|\|` | left |
| 13 | `?:` | right |
| 14 | `= += -= *= /= %= <<= >>= &= ^= \|=` | right |
| 15 | `,` | left |

## Deliberate restrictions
- **No parenthesised declarators.** `direct_declarator` has no `'(' declarator ')'` form, so function
  pointers and pointer-to-array declarators are not expressible (c-subset TYPE-15). `abstract_declarator`
  is restricted the same way.
- **No labels, `switch`, `goto`**, no designated initializers, no compound literals, no `_Generic`,
  no `_Static_assert` (see the `OUT` rows).
- `declaration_specifiers` is syntactically permissive (e.g. `long long long`); the semantic stage
  validates specifier combinations (Sprint 14).

## Known ambiguities and how the parser resolves them
1. **Typedef names.** `typedef_name ::= IDENT` makes `a * b;` ambiguous (declaration or expression) and
   `(T) - x` ambiguous (cast or subtraction). Resolution: the parser consults the set of typedef names in
   scope (the classic "lexer hack"); this is why the symbol table must exist before the parser can fully
   work (coordinate Sprints 08, 12, 13).
2. **Dangling else.** `else` binds to the nearest unmatched `if`.
3. **`sizeof`.** `sizeof ( T )` is a type when `T` starts a `type_name` (uses the same typedef lookup),
   otherwise a parenthesised expression.
4. **Unary vs. cast/paren.** `assignment_expr` as written needs lookahead for `unary_expr assignment_operator`;
   a recursive-descent/precedence-climbing parser parses `conditional_expr` first and then checks that the
   result is a unary expression (an lvalue candidate) when it sees an assignment operator.

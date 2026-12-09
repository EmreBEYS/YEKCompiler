# Token system

Defined in Sprint 00-03 (`yek-lexer`, with `Span` in `yek-diagnostics`). The lexer that produces these
tokens is Sprint 00-04, described in [lexer.md](lexer.md).

## Token
`Token { kind: TokenKind, span: Span }`: `Copy`, at most 16 bytes. A token stores **no text and no value**;
the spelling is `span.slice(source)`. Literal values (integer value, unescaped string bytes) are decoded by
the lexer on demand, so the source text is the single owner of every spelling.

`Span` is a half-open byte range `start..end` (`u32` offsets, so one source file is limited to 4 GiB).
Line/column are computed from offsets by `SourceFile::line_col` when rendering diagnostics, see [diagnostics.md](diagnostics.md).

## Token kinds
| Kind | Grammar name | Notes |
|---|---|---|
| `Ident` | `IDENT` | `[A-Za-z_][A-Za-z0-9_]*` that is not a keyword |
| `Keyword(Keyword)` | quoted literal | all 44 C17 keywords; see below |
| `IntConst` | `INT_CONST` | decimal, octal, hex, suffixes (LEX-02) |
| `CharConst` | `CHAR_CONST` | LEX-03 |
| `StringLiteral` | `STRING_LITERAL` | one literal; concatenation later (LEX-06) |
| `Punct(Punct)` | quoted literal | 48 punctuators, including `#` and `##` for the preprocessor |
| `Eof` | - | empty span at end of input |
| `Error` | - | text that is not a token (Sprint 00-04); see [lexer.md](lexer.md) |

## Keywords
All 44 C17 keywords are recognised, not only the supported ones. An `OUT` keyword (e.g. `goto`, `double`) is
still a keyword token; `Keyword::unsupported_feature()` returns the `c-subset.md` row id (e.g. `STMT-09`) so
the parser can emit `error: ... is not supported by yekc (see docs/c-subset.md, STMT-09)` rather than a
confusing syntax error (c-subset rule 2). Treating them as identifiers would be wrong: `double` would parse
as a typedef name.

## Punctuators
`Punct::match_prefix(s)` implements maximal munch (`a+++b` -> `++ + b`, `x>>=1` -> `>>=`). Digraphs and
trigraphs are `OUT` (LEX-07). `#` / `##` are tokens because the preprocessor needs them; stringification and
pasting are `OUT` (PP-06).

## Consistency tests
`crates/yek-lexer/tests/grammar_tokens.rs` checks against the docs:
- every quoted literal in `grammar.md` is a supported keyword or a punctuator;
- every supported keyword is used by the grammar;
- every unsupported keyword points at an existing `OUT` row of `c-subset.md`.

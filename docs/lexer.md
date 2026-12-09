# Lexer

Implemented in Sprint 00-04 (`yek-lexer`). Token types are described in [tokens.md](tokens.md).

```rust
let lexed = yek_lexer::lex(source);       // Lexed { tokens, errors }
let mut lx = yek_lexer::Lexer::new(source); // incremental: lx.next_token()
```

`tokens` always ends with exactly one `Eof` (empty span at the end of the input). `errors` is empty for valid
input. The lexer never panics and never fails outright: a defect yields a `LexError { kind, span }` and the
scan continues, so one run reports every lexical error.

## What it recognises
| Feature | Behaviour |
|---|---|
| LEX-01 | `[A-Za-z_][A-Za-z0-9_]*`; classified as keyword or `Ident`. Unsupported C17 keywords are still `Keyword` tokens. |
| LEX-02 | A *preprocessing number* is scanned as one unit (`123abc` is one bad token, not `123` + `abc`), then decoded. Decimal, octal (`0`, `017`), hex; suffix `u`, `l`, `ll` in any case/order (`lL` is invalid). Values above `u64::MAX` are an error. No sign: `-1` is `-` and `1`. |
| LEX-03 | `'x'` and `"..."` with `\n \t \r \a \b \f \v \\ \' \" \?`, octal (max 3 digits) and hex (greedy) escapes; values above 255 are an error. `char` is signed, so `'\xff'` is `-1`. Multi-character constants (`'ab'`) are an error. Non-ASCII bytes inside string literals pass through unchanged. |
| LEX-04 | 48 punctuators, maximal munch (`a+++b` = `++ + b`). |
| LEX-05 | `//` and `/* */` act as whitespace (non-nesting). A backslash-newline (or backslash-CRLF) is removed *anywhere*, including inside tokens and comments. |

## Line splicing without copying
The lexer looks *through* splices while scanning, so token spans point into the original text and
`token.text(source)` may contain `\`+newline. Anything that reads a spelling must use the decoders in
`yek_lexer::literal` (`decode_int`, `decode_char`, `decode_string`, `strip_splices`), which remove splices first.

## Values are decoded on demand
Tokens carry no values. `decode_int` returns `IntLiteral { value, radix, unsigned, longs }`; the C type
(`int`, `unsigned long`, ...) depends on the data model and is chosen by semantic analysis. The lexer already
runs the decoders to validate every literal, so `decode_*` on an error-free token cannot fail.

## Errors and recovery
| Situation | Error | Token produced |
|---|---|---|
| unterminated string / char / comment | `UnterminatedString` / `UnterminatedChar` / `UnterminatedComment` | literal token up to end of line (comment: nothing) |
| bad escape, empty or multi-char constant, bad integer | specific `LexErrorKind` | token of the intended kind |
| floating constant (`1.5`, `1e3`, `.5`) | `Unsupported { LEX-09 }` | `Error` |
| `L'a'`, `u"x"`, `U'x'`, `u8"x"`, non-ASCII outside strings | `Unsupported { LEX-08 }` | `Error` |
| `@`, `$`, `` ` ``, lone `\`, control characters | `InvalidCharacter` | `Error` |

Unsupported features say `... is not supported by yekc (see docs/c-subset.md, LEX-09)` (c-subset rule 2).
Each `LexError` has a stable code (`E0101`..`E0115`) and converts to a renderable diagnostic with
`LexError::to_diagnostic()`; see [diagnostics.md](diagnostics.md) for the output format and the code table.

## Not here
- Adjacent string concatenation (LEX-06, sprint 28) happens after lexing; tokens stay separate.
- `#include`, macros and conditionals (Sprint 00-30): `#` lexes as a punctuator.
- Trigraphs and digraphs (LEX-07) are not recognised; `<:` is `<` `:`.

## Tests
- `src/literal.rs` unit tests: every literal form and every error.
- `tests/lexer.rs`: behaviour per feature, splicing in every token class, error recovery, a realistic program,
  an exhaustive sweep of every string up to length 5 over an 11-character alphabet, and 4000 seeded random strings,
  all checking: ends in one `Eof`, spans ordered/in-bounds/on character boundaries, no empty tokens, no panic.

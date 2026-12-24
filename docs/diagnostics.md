# Diagnostics

Implemented in Sprint 00-05 (`yek-diagnostics`). Every stage reports problems as [`Diagnostic`] values;
only the driver decides where they are printed.

## Model
| Type | Purpose |
|---|---|
| `Span { start, end }` | Half-open byte range into one source text (Sprint 00-03). |
| `SourceFile { name, text }` | Text plus a line index. `line_col(offset)` gives 1-based line and column; columns count characters, not bytes. `\n` ends a line; a `\r` before it is dropped from the line text. |
| `Severity` | `Help < Note < Warning < Error`. Only `Error` makes compilation fail. |
| `Diagnostic` | severity, optional stable `code`, one-line `message`, primary `span` with optional `label`, `secondary` labelled spans, `notes`, `helps`. Built with `Diagnostic::error(msg, span).with_code(..).with_label(..)...`. |
| `DiagnosticSink` | Collects diagnostics in emission order; `error_count`, `warning_count`, `has_errors`, `render`, `summary`. |
| `render(&d, &file, &opts)` | Text output, see below. `RenderOptions { color }` adds ANSI colour (off by default; `yekc` does not enable it yet). |

The crate has no dependencies, and no stage prints on its own.

## Output format
```text
error[E0101]: invalid character '@'
 --> main.c:2:13
  |
2 |     int x = @;
  |             ^ not part of any C token

error: aborting due to 1 error (main.c)
```
- First line: `severity[code]: message`. Messages start lower-case and have no trailing period.
- `-->` gives `file:line:column` of the primary span.
- The primary span is underlined with `^`, secondary spans with `-`. Several labels on one line each get
  their own underline row; non-adjacent lines are separated by `...`.
- Tabs in the excerpt are shown as four spaces so underlines line up. A span crossing a line break is
  underlined to the end of its first line. A zero-width span (e.g. at end of file) draws one `^`.
- `= note:` and `= help:` lines follow the excerpt.
- Spans that are out of range or fall inside a UTF-8 character are clamped; rendering never panics.
- Wide (CJK) and combining characters are assumed to take one terminal cell.

## Driver behaviour (`yekc`)
For each input file `yekc` reads the text, lexes and parses it, runs semantic analysis on a file without syntax
errors (names, scopes, types, expressions and functions, Sprint 00-16), and prints every diagnostic to **stderr**; then a summary line.
Exit codes: `0` success, `1` input had errors or could not be read, `2` usage error, `3` valid input but
compilation is not implemented yet (this changes as the pipeline grows). Unreadable or non-UTF-8 files report
`yekc: error: cannot read '<path>': <reason>` and exit `1`.

## Code registry
Codes are stable: never reused, never renumbered. A removed diagnostic keeps its number reserved.
Ranges: `E01xx` lexer, `E02xx` parser, `E03xx` semantic analysis, `E04xx` IR and backend, `E09xx` driver.
Warnings will use `W` with the same ranges.

| Code | Stage | Meaning |
|---|---|---|
| E0101 | lexer | invalid character |
| E0102 | lexer | construct not supported by yekc (message names the `docs/c-subset.md` row, e.g. `LEX-09`) |
| E0103 | lexer | unterminated `/*` comment |
| E0104 | lexer | unterminated string literal |
| E0105 | lexer | unterminated character constant |
| E0106 | lexer | empty character constant `''` |
| E0107 | lexer | multi-character constant |
| E0108 | lexer | unknown escape sequence |
| E0109 | lexer | `\x` with no hex digits |
| E0110 | lexer | escape value does not fit in a byte |
| E0111 | lexer | integer constant too large |
| E0112 | lexer | `0x` with no digits |
| E0113 | lexer | invalid digit in octal constant |
| E0114 | lexer | invalid integer suffix |
| E0115 | lexer | source larger than 4 GiB |
| E0201 | parser | unexpected token (`expected <what>, found <token>`) |
| E0202 | parser | construct that a later sprint implements (message names the `docs/c-subset.md` row and the sprint) |
| E0203 | parser | invalid left-hand side of an assignment (not a `unary_expr`) |
| E0204 | parser | literal token that could not be decoded and was not already reported by the lexer |
| E0205 | parser | keyword outside the C subset used as a declaration specifier (`float`, `union`, `volatile`, `register`, ...; message names the `docs/c-subset.md` row) |
| E0206 | parser | declaration without a type specifier (implicit `int`, DECL-09) |
| E0207 | parser | statement form outside the C subset (`switch`, `case`, `default`, `goto`, labels; message names the `docs/c-subset.md` row) |
| E0208 | parser | compound literal `(int){1}`, outside the C subset (DECL-10) |
| E0301 | sema | redefinition: a second function body or a second initialized declaration of a file-scope variable (secondary label on the first definition) |
| E0302 | sema | a name redeclared as a different kind of symbol (function vs variable vs typedef name; secondary label on the first declaration) |
| E0303 | sema | a local variable or parameter declared twice in one scope (secondary label on the first declaration) |
| E0304 | sema | use of an identifier, or call to a function, with no visible declaration |
| E0305 | sema | type specifiers that do not name a type (`short char`, `long long long`) |
| E0306 | sema | a variable or parameter of type `void` |
| E0307 | sema | a function declarator with an initializer |
| E0308 | sema | a function that returns a function |
| E0309 | sema | declarations of one function or file-scope variable disagree on its type (secondary label on the first declaration) |
| E0310 | sema | assignment, `++` or `--` on a `const` variable or parameter (secondary label on its declaration) |
| E0311 | sema | assignment, `++` or `--` on something that is not a variable or parameter |
| E0312 | sema | integer constant that fits no type allowed for its suffix |
| E0313 | sema | an expression of type `void` used as a value |
| E0314 | sema | a function used without calling it (function pointers are TYPE-15) |
| E0315 | sema | the called expression is not a function |
| E0316 | sema | too few or too many arguments (secondary label on the function's declaration) |
| E0317 | sema | `sizeof` of `void` or of a function |
| E0318 | sema | file-scope initializer that is not a constant expression |
| E0319 | sema | overflow, division by zero or an invalid shift count in a constant expression |
| E0320 | sema | string literal: needs array types (TYPE-07, Sprint 00-28) |
| E0321 | sema | `return` with an expression in a `void` function (secondary label on the function) |
| E0322 | sema | `return` without a value in a function that returns one (secondary label on the function) |
| E0323 | sema | `break` or `continue` outside a loop |
| E0324 | sema | unnamed parameter in a function definition |
| E0325 | sema | `main` declared with another type than `int (void)` |

The test `lexer_codes_are_documented` in `crates/yek-lexer/tests/lexer.rs` fails if a lexer code is missing here.

## Writing a diagnostic (for later sprints)
1. Add a variant (or a new code) in your stage, and a row to the table above.
2. Convert to `Diagnostic` in your crate (see `LexError::to_diagnostic`); give it a code, a message that states what
   is wrong, a label that says where, and a `help:` only when the fix is certain.
3. Unsupported-feature errors must name the feature row: `<construct> is not supported by yekc (see docs/c-subset.md, <ID>)`.
4. Add a rendering test that pins the full text.

## Not here
- Multi-file source maps and `#include` locations: Sprint 00-30 (a `Span` has no file id yet).
- Colour auto-detection, `--color`, `-Werror`, `--error-limit`, JSON output: no sprint assigned.
- Warnings: the type exists but no stage emits one yet.

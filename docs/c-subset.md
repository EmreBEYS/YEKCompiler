# YEKCompiler C subset (V1 scope)

Status: **Sprint 00-02 specification; features become DONE as their sprint lands (so far LEX-01..05, Sprint 00-04).** Every other `IN` feature is
`PLANNED`; a feature may only be marked `DONE` in the sprint that implements it, together with its tests
(see CONTRIBUTING: no claim without tests).

The reference language is **ISO C17 (ISO/IEC 9899:2018)**. `yekc` implements a *documented subset* of it. It is
not a conforming implementation, and no compatibility with GCC/Clang extensions is claimed.

## 1. Rules for the subset
1. **Hosted environment.** Programs start at `int main(void)` / `int main(int, char **)`.
2. **Unsupported means an error, never silent.** A construct marked `OUT` must produce a diagnostic that says
   `unsupported` (not a generic syntax error), so users can tell "not yet" from "invalid C".
3. **No extensions.** GNU/MSVC extensions (`__attribute__`, `__declspec`, statement expressions, inline asm,
   `__int128`, ...) are `OUT`.
4. **Undefined behaviour is not diagnosed** unless a row says so. The compiler may assume it does not occur.
5. **Sprint column** = the sprint in which the feature works end to end (parse, check, lower, generate code),
   not the sprint where its syntax is first parsed. The grammar in [grammar.md](grammar.md) is the full V1
   syntax; the parser sprints (07-11) may accept it ahead of the semantic sprints.
6. Adding or removing a row needs a change to this file in the same PR. Changing the scope of a released
   feature needs an ADR.

## 2. Feature matrix
Scope: `IN` = in V1 (1.0.0), status `PLANNED` until implemented. `OUT` = not in V1, sprint `-`, and the last column gives the reason.

### 2.1 Lexical
| ID | Feature | Scope | Sprint | Status / reason |
|---|---|---|---|---|
| LEX-01 | Keywords of the subset, ASCII identifiers (`[A-Za-z_][A-Za-z0-9_]*`) | IN | 04 | DONE |
| LEX-02 | Integer constants: decimal, octal, hex; suffixes `u`, `l`, `ul`, `ll`, `ull` (any case/order) | IN | 04 | DONE |
| LEX-03 | Character constants and string literals with escapes `\n \t \r \a \b \f \v \\ \' \" \? \0`, octal `\ooo`, hex `\xHH` | IN | 04 | DONE |
| LEX-04 | All punctuators used by the grammar | IN | 04 | DONE |
| LEX-05 | `//` and `/* */` comments; backslash-newline line splicing | IN | 04 | DONE |
| LEX-06 | Adjacent string literal concatenation | IN | 28 | PLANNED |
| LEX-07 | Trigraphs, digraphs | OUT | - | Obsolete; not worth the lexer complexity |
| LEX-08 | Universal character names, non-ASCII identifiers, `L""` `u""` `U""` `u8""` literals | OUT | - | Needs an encoding design; revisit after 1.0 |
| LEX-09 | Floating constants (`1.0`, `1e3`, hex floats) | OUT | - | See TYPE-11 |

### 2.2 Types
| ID | Feature | Scope | Sprint | Status / reason |
|---|---|---|---|---|
| TYPE-01 | `void` | IN | 14 | DONE |
| TYPE-02 | `char`, `signed char`, `unsigned char` | IN | 14 | DONE |
| TYPE-03 | `short`, `int`, `long`, `long long` and their `unsigned` forms | IN | 14 | DONE |
| TYPE-04 | `_Bool` | IN | 14 | DONE |
| TYPE-05 | `const` qualifier (tracked and enforced on assignment) | IN | 14 | DONE |
| TYPE-06 | Object pointers, any depth | IN | 28 | PLANNED |
| TYPE-07 | Fixed-size arrays (constant length), multi-dimensional, array-to-pointer decay | IN | 28 | PLANNED |
| TYPE-08 | `struct` (definition, tag, member access, pass/return by value) | IN | 29 | PLANNED |
| TYPE-09 | `enum` with integer constants | IN | 29 | PLANNED |
| TYPE-10 | `typedef` | IN | 29 | PLANNED |
| TYPE-11 | `float`, `double`, `long double`, `_Complex` | OUT | - | No sprint is assigned to floating point or its ABI; add a sprint (ADR) before 1.0 or ship integer-only |
| TYPE-12 | `union` | OUT | - | Rare in the target programs; layout rules deferred |
| TYPE-13 | Bit-fields | OUT | - | Implementation-defined layout |
| TYPE-14 | Variable length arrays | OUT | - | Optional since C11 |
| TYPE-15 | Function pointers | OUT | - | Grammar omits parenthesised declarators (see grammar.md) |
| TYPE-16 | `volatile`, `restrict`, `_Atomic`, `_Alignas`/`_Alignof`, `_Thread_local`, `_Noreturn`, `inline` | OUT | - | No optimizer or runtime support yet |
| TYPE-17 | `auto`, `register` storage classes | OUT | - | Obsolete in effect |
| TYPE-18 | `_Static_assert`, `_Generic` | OUT | - | Deferred |

### 2.3 Declarations and functions
| ID | Feature | Scope | Sprint | Status / reason |
|---|---|---|---|---|
| DECL-01 | Local variable declarations with scalar initializers | IN | 08 | DONE |
| DECL-02 | Function definitions (prototype style), recursion | IN | 11 | DONE |
| DECL-03 | Function prototypes (declarations), `(void)` parameter list | IN | 11 | DONE |
| DECL-04 | File-scope variables | IN | 29 | PLANNED |
| DECL-05 | `static` (file scope: internal linkage; block scope: static storage) and `extern` | IN | 29 | PLANNED |
| DECL-06 | Brace initializers for arrays and structs (positional, no designators) | IN | 29 | PLANNED |
| DECL-07 | Calling a variadic function declared with `...` (e.g. `printf`) | IN | 31 | PLANNED |
| DECL-08 | Defining variadic functions (`<stdarg.h>`) | OUT | - | Needs per-ABI `va_list` |
| DECL-09 | K&R (old-style) definitions, implicit `int`, implicit function declarations | OUT | - | Removed or obsolete in C17/C99 |
| DECL-10 | Designated initializers, compound literals | OUT | - | Deferred |

### 2.4 Statements
| ID | Feature | Scope | Sprint | Status / reason |
|---|---|---|---|---|
| STMT-01 | Expression statement, null statement | IN | 09 | DONE |
| STMT-02 | Compound statement (block) with mixed declarations and statements | IN | 09 | DONE |
| STMT-03 | `if` / `else` | IN | 09 | DONE |
| STMT-04 | `while`, `do ... while` | IN | 10 | DONE |
| STMT-05 | `for` (including a declaration in the first clause) | IN | 10 | DONE |
| STMT-06 | `break`, `continue` | IN | 10 | DONE |
| STMT-07 | `return` | IN | 11 | DONE |
| STMT-08 | `switch` / `case` / `default` | OUT | - | Candidate for revisit at Sprint 39; lowering needs jump tables |
| STMT-09 | `goto` and labels | OUT | - | Irreducible control flow complicates the CFG work |

### 2.5 Expressions
| ID | Feature | Scope | Sprint | Status / reason |
|---|---|---|---|---|
| EXPR-01 | Integer and character constants, identifiers, parenthesised expressions | IN | 07 | DONE |
| EXPR-02 | Unary `+ - ~ !` | IN | 07 | DONE |
| EXPR-03 | Binary `+ - * / %`, shifts, bitwise `& ^ \|` | IN | 07 | DONE |
| EXPR-04 | Relational and equality operators | IN | 07 | DONE |
| EXPR-05 | `&&` and `\|\|` with short-circuit evaluation | IN | 07 | DONE |
| EXPR-06 | Assignment `=` and compound assignment (`+=` ... `\|=`) | IN | 07 | DONE |
| EXPR-07 | Prefix and postfix `++` / `--` | IN | 07 | DONE |
| EXPR-08 | Conditional `?:` and comma operator | IN | 07 | DONE |
| EXPR-09 | Function call | IN | 11 | DONE |
| EXPR-10 | Casts, `sizeof` (type and expression) | IN | 15 | DONE |
| EXPR-11 | Integer promotions and usual arithmetic conversions (ISO 6.3.1) | IN | 15 | DONE |
| EXPR-12 | `&` address-of, `*` dereference, subscript `[]`, pointer arithmetic | IN | 28 | PLANNED |
| EXPR-13 | Member access `.` and `->` | IN | 29 | PLANNED |
| EXPR-14 | Integer constant expressions (array sizes, enum values, `#if`) | IN | 15 | DONE |

### 2.6 Preprocessor
| ID | Feature | Scope | Sprint | Status / reason |
|---|---|---|---|---|
| PP-01 | `#include "file"` and `#include <file>` with include paths | IN | 30 | PLANNED |
| PP-02 | `#define` / `#undef`, object-like macros | IN | 30 | PLANNED |
| PP-03 | Function-like macros (no variadic) | IN | 30 | PLANNED |
| PP-04 | `#if` `#elif` `#else` `#endif` `#ifdef` `#ifndef`, `defined` | IN | 30 | PLANNED |
| PP-05 | `#error`; `__FILE__`, `__LINE__`, `__STDC__`, `__STDC_VERSION__` (=201710L) | IN | 30 | PLANNED |
| PP-06 | `#` stringification and `##` token pasting | OUT | - | Deferred until the base preprocessor is tested |
| PP-07 | Variadic macros, `_Pragma`, `#pragma`, `#line` | OUT | - | `#pragma` is ignored with a warning; others error |

### 2.7 Library and tooling
| ID | Feature | Scope | Sprint | Status / reason |
|---|---|---|---|---|
| LIB-01 | Linking against the platform C library; using the system headers needed by a documented list of programs | IN | 31 | PLANNED |
| LIB-02 | Multiple translation units, external linkage | IN | 32 | PLANNED |
| LIB-03 | Standard headers shipped with `yekc` | OUT | - | System headers are used; shipping our own is post-1.0 |

## 3. Implementation-defined choices
These are decisions for `yekc`, recorded so tests and the type system (Sprint 14) have one source of truth.
They are choices, not claims about what any other compiler does.

| Topic | Choice |
|---|---|
| Byte | 8 bits; two's-complement signed integers |
| `char` signedness | **signed on every target** (deliberate, uniform; revisit at Sprint 36 for ARM64 Linux) |
| Data model, Linux and macOS (x86-64, ARM64) | LP64: `int` 32, `long` 64, `long long` 64, pointer 64 |
| Data model, Windows (x86-64, ARM64) | LLP64: `int` 32, `long` **32**, `long long` 64, pointer 64 |
| `size_t`, `ptrdiff_t` | 64-bit (`unsigned long` on LP64, `unsigned long long` on LLP64) |
| `_Bool` | 1 byte, values 0 or 1 |
| Conversion of a value that does not fit a signed type | Wraps around (modulo 2^N) |
| `>>` of a negative value | Arithmetic shift (the sign bit is copied) |
| Signed overflow, shifts out of range, division by zero | Undefined; not diagnosed (except constant expressions, which are errors) |
| Evaluation order of operands and arguments | Unspecified, as in ISO C; `&&`, `\|\|`, `?:`, `,` are sequenced |
| Struct layout | Natural alignment per the target ABI (details in Sprint 29) |

## 4. Diagnostics policy for out-of-scope input
- `OUT` construct: `error: <construct> is not supported by yekc (see docs/c-subset.md, <ID>)`.
- Valid C17 that uses only `OUT` features is *not* a compiler bug; it is a documented limitation.
- Invalid C is reported with normal diagnostics, rendered as described in [diagnostics.md](diagnostics.md).

## 5. Definition of "supported"
A feature row becomes `DONE` only when all hold: implemented in every stage it touches; at least one positive
and one negative test; documented here; verified on the CI matrix. The `docs` integration test
(`crates/yekc/tests/docs.rs`) enforces the table format and that no row is `DONE` without being `IN`.

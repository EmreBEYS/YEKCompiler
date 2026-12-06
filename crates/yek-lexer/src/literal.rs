//! Decoding of literal spellings (LEX-02, LEX-03).
//!
//! Tokens carry no values (see [`crate::Token`]); these functions turn the source text of
//! a token into its value. All of them accept text that still contains backslash-newline
//! line splices (LEX-05), so they can be handed `token.text(source)` directly.

use crate::LexErrorKind;
use std::borrow::Cow;

/// Removes backslash-newline (and backslash-CRLF) line splices.
pub fn strip_splices(s: &str) -> Cow<'_, str> {
    if !s.contains('\\') {
        return Cow::Borrowed(s);
    }
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let mut copied = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            let n = splice_len(b, i);
            if n > 0 {
                out.push_str(&s[copied..i]);
                i += n;
                copied = i;
                continue;
            }
        }
        i += 1;
    }
    if copied == 0 {
        return Cow::Borrowed(s);
    }
    out.push_str(&s[copied..]);
    Cow::Owned(out)
}

/// Length of the line splice (`\` + newline) starting at `i`, or 0.
pub(crate) fn splice_len(b: &[u8], i: usize) -> usize {
    match (b.get(i), b.get(i + 1), b.get(i + 2)) {
        (Some(b'\\'), Some(b'\n'), _) => 2,
        (Some(b'\\'), Some(b'\r'), Some(b'\n')) => 3,
        _ => 0,
    }
}

/// Number base of an integer constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Radix {
    /// `123`
    Decimal,
    /// `0123` (and plain `0`)
    Octal,
    /// `0x7B`
    Hex,
}

/// The decoded form of an `INT_CONST`.
///
/// The C type (`int`, `unsigned long`, ...) depends on the value, the radix, the suffix and
/// the data model, so it is chosen by semantic analysis (Sprint 00-14), not here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntLiteral {
    /// Magnitude (a constant has no sign; `-1` is unary minus applied to `1`).
    pub value: u64,
    /// Base the constant was written in.
    pub radix: Radix,
    /// A `u` or `U` suffix was present.
    pub unsigned: bool,
    /// Number of `l` letters in the suffix: 0 (none), 1 (`l`) or 2 (`ll`).
    pub longs: u8,
}

/// Decodes an integer constant such as `42`, `0x2Au`, `017L`, `1ULL`.
///
/// Suffix: at most one `u`/`U` and either `l`/`L` or `ll`/`LL` (same case), in any order.
pub fn decode_int(text: &str) -> Result<IntLiteral, LexErrorKind> {
    let text = strip_splices(text);
    let b = text.as_bytes();
    let (radix, digits_start) = if b.len() > 1 && b[0] == b'0' && matches!(b[1], b'x' | b'X') {
        (Radix::Hex, 2)
    } else if b.first() == Some(&b'0') {
        (Radix::Octal, 1)
    } else {
        (Radix::Decimal, 0)
    };
    let base: u64 = match radix {
        Radix::Hex => 16,
        Radix::Octal => 8,
        Radix::Decimal => 10,
    };

    let mut i = digits_start;
    let mut value: u64 = 0;
    let mut overflow = false;
    while i < b.len() {
        let Some(d) = (b[i] as char).to_digit(16) else {
            break;
        };
        // For non-hex radixes only decimal digits belong to the number; letters start the suffix.
        if radix != Radix::Hex && !b[i].is_ascii_digit() {
            break;
        }
        if u64::from(d) >= base {
            // `08`, `09`: a decimal digit that is not octal.
            return Err(LexErrorKind::InvalidDigit(b[i] as char));
        }
        match value
            .checked_mul(base)
            .and_then(|v| v.checked_add(u64::from(d)))
        {
            Some(v) => value = v,
            None => overflow = true,
        }
        i += 1;
    }
    if radix == Radix::Hex && i == digits_start {
        return Err(LexErrorKind::MissingHexDigits);
    }

    let (mut unsigned, mut longs) = (false, 0u8);
    let suffix = &b[i..];
    let mut j = 0;
    while j < suffix.len() {
        match suffix[j] {
            b'u' | b'U' if !unsigned => {
                unsigned = true;
                j += 1;
            }
            c @ (b'l' | b'L') if longs == 0 => {
                if suffix.get(j + 1) == Some(&c) {
                    longs = 2;
                    j += 2;
                } else {
                    longs = 1;
                    j += 1;
                }
            }
            _ => return Err(LexErrorKind::InvalidIntSuffix),
        }
    }
    if overflow {
        return Err(LexErrorKind::IntegerOverflow);
    }
    Ok(IntLiteral {
        value,
        radix,
        unsigned,
        longs,
    })
}

/// Decodes one escape sequence. `b[*i]` is the byte after the backslash; `*i` is advanced.
fn decode_escape(b: &[u8], i: &mut usize) -> Result<u8, LexErrorKind> {
    let Some(&c) = b.get(*i) else {
        return Err(LexErrorKind::InvalidEscape('\\'));
    };
    *i += 1;
    Ok(match c {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'a' => 7,
        b'b' => 8,
        b'f' => 12,
        b'v' => 11,
        b'\\' => b'\\',
        b'\'' => b'\'',
        b'"' => b'"',
        b'?' => b'?',
        b'0'..=b'7' => {
            // Up to three octal digits; the first is `c`.
            let mut v = u32::from(c - b'0');
            let mut n = 1;
            while n < 3 {
                match b.get(*i) {
                    Some(&d @ b'0'..=b'7') => {
                        v = v * 8 + u32::from(d - b'0');
                        *i += 1;
                        n += 1;
                    }
                    _ => break,
                }
            }
            u8::try_from(v).map_err(|_| LexErrorKind::EscapeOutOfRange)?
        }
        b'x' => {
            let start = *i;
            let mut v: u32 = 0;
            while let Some(d) = b.get(*i).and_then(|&d| (d as char).to_digit(16)) {
                v = v.saturating_mul(16).saturating_add(d);
                *i += 1;
            }
            if *i == start {
                return Err(LexErrorKind::HexEscapeWithoutDigits);
            }
            u8::try_from(v).map_err(|_| LexErrorKind::EscapeOutOfRange)?
        }
        other => return Err(LexErrorKind::InvalidEscape(other as char)),
    })
}

/// Decodes a character constant including its quotes, e.g. `'a'` or `'\n'`.
///
/// The value is the byte converted to `char`, which is signed on every target
/// (`docs/c-subset.md`), so `'\xff'` is `-1`. Type `int` is applied by semantic analysis.
pub fn decode_char(text: &str) -> Result<i32, LexErrorKind> {
    let text = strip_splices(text);
    let b = text.as_bytes();
    if b.len() < 2 || b[0] != b'\'' || b[b.len() - 1] != b'\'' {
        return Err(LexErrorKind::UnterminatedChar);
    }
    let inner = &b[1..b.len() - 1];
    if inner.is_empty() {
        return Err(LexErrorKind::EmptyCharConst);
    }
    let mut i = 1; // bytes consumed: the first character, or the backslash for an escape
    let byte = if inner[0] == b'\\' {
        decode_escape(inner, &mut i)?
    } else if inner[0].is_ascii() {
        inner[0]
    } else {
        return Err(LexErrorKind::Unsupported {
            feature: "LEX-08",
            what: "a non-ASCII character constant",
        });
    };
    if i != inner.len() {
        return Err(LexErrorKind::MultiCharConst);
    }
    Ok(i32::from(byte as i8))
}

/// Decodes a string literal including its quotes into its bytes (no terminating NUL).
///
/// Non-ASCII source bytes are copied through unchanged, i.e. a UTF-8 source yields UTF-8 data.
pub fn decode_string(text: &str) -> Result<Vec<u8>, LexErrorKind> {
    let text = strip_splices(text);
    let b = text.as_bytes();
    if b.len() < 2 || b[0] != b'"' || b[b.len() - 1] != b'"' {
        return Err(LexErrorKind::UnterminatedString);
    }
    let inner = &b[1..b.len() - 1];
    let mut out = Vec::with_capacity(inner.len());
    let mut i = 0;
    while i < inner.len() {
        if inner[i] == b'\\' {
            i += 1;
            out.push(decode_escape(inner, &mut i)?);
        } else {
            out.push(inner[i]);
            i += 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(s: &str) -> IntLiteral {
        decode_int(s).unwrap_or_else(|e| panic!("{s}: {e}"))
    }

    #[test]
    fn decimal_octal_hex() {
        assert_eq!(int("0").value, 0);
        assert_eq!(int("0").radix, Radix::Octal);
        assert_eq!(int("42").radix, Radix::Decimal);
        assert_eq!(int("017").value, 15);
        assert_eq!(int("0x2A").value, 42);
        assert_eq!(int("0XfF").value, 255);
        assert_eq!(int("18446744073709551615").value, u64::MAX);
        assert_eq!(int("0xFFFFFFFFFFFFFFFF").value, u64::MAX);
    }

    #[test]
    fn suffixes_any_case_and_order() {
        for s in ["1u", "1U"] {
            assert_eq!((int(s).unsigned, int(s).longs), (true, 0));
        }
        for s in ["1l", "1L"] {
            assert_eq!((int(s).unsigned, int(s).longs), (false, 1));
        }
        for s in ["1ll", "1LL"] {
            assert_eq!((int(s).unsigned, int(s).longs), (false, 2));
        }
        for s in ["1ul", "1UL", "1lu", "1Lu", "1uL"] {
            assert_eq!((int(s).unsigned, int(s).longs), (true, 1), "{s}");
        }
        for s in ["1ull", "1ULL", "1llu", "1LLU", "1uLL", "1llU"] {
            assert_eq!((int(s).unsigned, int(s).longs), (true, 2), "{s}");
        }
        assert_eq!(int("0x1fUL").value, 0x1f);
    }

    #[test]
    fn bad_integers() {
        assert_eq!(decode_int("08"), Err(LexErrorKind::InvalidDigit('8')));
        assert_eq!(decode_int("0129"), Err(LexErrorKind::InvalidDigit('9')));
        assert_eq!(decode_int("0x"), Err(LexErrorKind::MissingHexDigits));
        assert_eq!(decode_int("0xg"), Err(LexErrorKind::MissingHexDigits));
        assert_eq!(decode_int("1lL"), Err(LexErrorKind::InvalidIntSuffix));
        assert_eq!(decode_int("1lll"), Err(LexErrorKind::InvalidIntSuffix));
        assert_eq!(decode_int("1uu"), Err(LexErrorKind::InvalidIntSuffix));
        assert_eq!(decode_int("1abc"), Err(LexErrorKind::InvalidIntSuffix));
        assert_eq!(decode_int("0b101"), Err(LexErrorKind::InvalidIntSuffix));
        assert_eq!(decode_int("1_000"), Err(LexErrorKind::InvalidIntSuffix));
        assert_eq!(
            decode_int("18446744073709551616"),
            Err(LexErrorKind::IntegerOverflow)
        );
        assert_eq!(
            decode_int("0x10000000000000000"),
            Err(LexErrorKind::IntegerOverflow)
        );
    }

    #[test]
    fn splices_inside_constants() {
        assert_eq!(int("12\\\n34").value, 1234);
        assert_eq!(int("0x\\\r\n1F").value, 0x1f);
        assert_eq!(strip_splices("a\\\nb"), "ab");
        assert_eq!(strip_splices("a\\b"), "a\\b");
    }

    #[test]
    fn char_constants() {
        assert_eq!(decode_char("'a'"), Ok(97));
        assert_eq!(decode_char("'\\n'"), Ok(10));
        assert_eq!(decode_char("'\\0'"), Ok(0));
        assert_eq!(decode_char("'\\101'"), Ok(65));
        assert_eq!(decode_char("'\\x41'"), Ok(65));
        assert_eq!(decode_char("'\\''"), Ok(39));
        assert_eq!(decode_char("'\"'"), Ok(34));
        assert_eq!(decode_char("'\\\\'"), Ok(92));
        // char is signed.
        assert_eq!(decode_char("'\\xff'"), Ok(-1));
        assert_eq!(decode_char("'\\377'"), Ok(-1));
        for (esc, v) in [
            ("a", 7),
            ("b", 8),
            ("f", 12),
            ("r", 13),
            ("t", 9),
            ("v", 11),
            ("?", 63),
        ] {
            assert_eq!(decode_char(&format!("'\\{esc}'")), Ok(v), "{esc}");
        }
    }

    #[test]
    fn bad_char_constants() {
        assert_eq!(decode_char("''"), Err(LexErrorKind::EmptyCharConst));
        assert_eq!(decode_char("'ab'"), Err(LexErrorKind::MultiCharConst));
        assert_eq!(decode_char("'\\nn'"), Err(LexErrorKind::MultiCharConst));
        assert_eq!(decode_char("'\\q'"), Err(LexErrorKind::InvalidEscape('q')));
        assert_eq!(decode_char("'\\400'"), Err(LexErrorKind::EscapeOutOfRange));
        assert_eq!(decode_char("'\\x100'"), Err(LexErrorKind::EscapeOutOfRange));
        assert_eq!(
            decode_char("'\\xg'"),
            Err(LexErrorKind::HexEscapeWithoutDigits)
        );
        assert!(matches!(
            decode_char("'é'"),
            Err(LexErrorKind::Unsupported {
                feature: "LEX-08",
                ..
            })
        ));
        assert_eq!(decode_char("'a"), Err(LexErrorKind::UnterminatedChar));
    }

    #[test]
    fn strings() {
        assert_eq!(decode_string("\"\""), Ok(vec![]));
        assert_eq!(decode_string("\"hi\\n\""), Ok(b"hi\n".to_vec()));
        assert_eq!(decode_string("\"a\\0b\""), Ok(vec![b'a', 0, b'b']));
        // Octal escapes take at most three digits; the fourth is literal.
        assert_eq!(decode_string("\"\\1011\""), Ok(b"A1".to_vec()));
        // Hex escapes are greedy.
        assert_eq!(
            decode_string("\"\\x4142\""),
            Err(LexErrorKind::EscapeOutOfRange)
        );
        assert_eq!(decode_string("\"\\x41g\""), Ok(b"Ag".to_vec()));
        assert_eq!(decode_string("\"\\\"\\\\\""), Ok(b"\"\\".to_vec()));
        assert_eq!(decode_string("\"é\""), Ok("é".as_bytes().to_vec()));
        assert_eq!(decode_string("\"ab\\\ncd\""), Ok(b"abcd".to_vec()));
        assert_eq!(
            decode_string("\"\\z\""),
            Err(LexErrorKind::InvalidEscape('z'))
        );
        assert_eq!(
            decode_string("\"abc"),
            Err(LexErrorKind::UnterminatedString)
        );
    }
}

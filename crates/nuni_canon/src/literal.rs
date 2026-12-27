//! Literal values, for patterns and expressions alike: a string or a character is the bytes it stands for, so `'A'` and
//! `'\u{0041}'` are the same pattern. The lexer has checked each token; on one it rejected, the result is merely some value.

use nuni_syntax::TokenKind;

/// An `Int` token's value. In decimal it fits, but for 2^63, which stands after a `-`; the hexadecimal digits are the bits.
pub(crate) fn int_value(token: &[u8]) -> i64 {
    let fold = |digits: &[u8], base: i64, digit: fn(u8) -> u8| {
        digits.iter().fold(0i64, |n, &d| n.wrapping_mul(base).wrapping_add(i64::from(digit(d))))
    };
    // Decimal digits by subtraction: `to_digit` dominated each int literal's cost.
    match token.strip_prefix(b"0x") {
        Some(hex) => fold(hex, 16, |d| (d as char).to_digit(16).unwrap_or(0) as u8),
        None => fold(token, 10, |d| d.wrapping_sub(b'0')),
    }
}

/// Appends to `out` the UTF-8 a `Char`, `String` or `MultiString` token stands for.
pub(crate) fn text(token: &[u8], kind: TokenKind, out: &mut Vec<u8>) {
    let quotes = if kind == TokenKind::MultiString { 3 } else { 1 };
    let mut rest = token.get(quotes..token.len().saturating_sub(quotes)).unwrap_or_default();
    while let Some(at) = rest.iter().position(|&b| b == b'\\') {
        out.extend_from_slice(&rest[..at]);
        let escape = &rest[at + 1..];
        let taken = match escape.first() {
            Some(b'u') => {
                let close = escape.iter().position(|&b| b == b'}').unwrap_or(escape.len());
                let digits = escape.get(2..close).unwrap_or_default();
                let code = std::str::from_utf8(digits).ok().and_then(|d| u32::from_str_radix(d, 16).ok());
                let c = code.and_then(char::from_u32).unwrap_or(char::REPLACEMENT_CHARACTER);
                out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                close + 1
            }
            Some(&b) => {
                out.push(match b {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b => b,
                });
                1
            }
            None => 0,
        };
        rest = &escape[taken.min(escape.len())..];
    }
    out.extend_from_slice(rest);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(token: &str, kind: TokenKind) -> String {
        let mut out = Vec::new();
        text(token.as_bytes(), kind, &mut out);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn a_number_is_its_value_or_its_bits() {
        assert_eq!(int_value(b"0"), 0);
        assert_eq!(int_value(b"16"), int_value(b"0x10"));
        assert_eq!(int_value(b"9223372036854775807"), i64::MAX);
        assert_eq!(int_value(b"9223372036854775808").wrapping_neg(), i64::MIN);
        assert_eq!(int_value(b"0xFFFFFFFFFFFFFFFF"), -1);
        assert_eq!(int_value(b"0x8000000000000000"), i64::MIN);
    }

    #[test]
    fn a_text_is_what_it_stands_for() {
        use TokenKind::{Char, MultiString, String as Str};
        for (token, kind, want) in [
            (r#""it's""#, Str, "it's"),
            (r#""it\'s""#, Str, "it's"),
            (r#""a\nb\t\\\r""#, Str, "a\nb\t\\\r"),
            (r#""\u{00041}\u{1F600}\u{FFFF}""#, Str, "A\u{1F600}\u{FFFF}"),
            (r"'\u{0041}'", Char, "A"),
            (r"'\''", Char, "'"),
            ("'é'", Char, "é"),
            ("\"\"\"a\r\n\\\"b\"\"\"", MultiString, "a\r\n\"b"),
            (r#""""#, Str, ""),
            // Of tokens that were rejected.
            (r#""\q""#, Str, "q"),
            (r"'\u{D800}'", Char, "\u{FFFD}"),
            (r#""\u{12""#, Str, "\u{12}"),
        ] {
            assert_eq!(t(token, kind), want, "{token}");
        }
    }
}

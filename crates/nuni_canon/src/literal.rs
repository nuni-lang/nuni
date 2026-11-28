//! Pattern literals' values as Elm's parser builds them (`Parse/Number.hs`, `Parse/String.hs`,
//! `Elm/String.hs` `fromChunks`). Exhaustiveness compares them, so two are equal exactly when
//! Elm's are: `'A'` and `'\u{0041}'` differ, `"it's"` and `"it\'s"` do not. The lexer has
//! checked each token; on one it rejected, the result is merely some value.

use nuni_syntax::TokenKind;

/// An `Int` token's value: decimal digits accumulated in a wrapping 64-bit `Int`, as Elm's
/// `chompInt` does, or `0x` hex digits (the lexer ends a hex literal before it wraps).
pub(crate) fn int_value(token: &[u8]) -> i64 {
    let fold = |digits: &[u8], base: i64| {
        digits.iter().fold(0i64, |n, &d| {
            let d = (d as char).to_digit(16).unwrap_or(0);
            n.wrapping_mul(base).wrapping_add(i64::from(d))
        })
    };
    match token.strip_prefix(b"0x") {
        Some(hex) => fold(hex, 16),
        None => fold(token, 10),
    }
}

/// A `Char`, `String` or `MultiString` token's text as Elm keeps it: what is written between
/// the quotes, escapes as written, except that `\u{…}` becomes `\uXXXX` (two of them for a
/// code point of 0xFFFF or more), a `'` in a string and a `"` in a char gain a backslash, and
/// a raw newline or carriage return in a `"""` string becomes `\n` or `\r`.
pub(crate) fn text(token: &[u8], kind: TokenKind) -> Vec<u8> {
    let quotes = if kind == TokenKind::MultiString { 3 } else { 1 };
    let inner = token.get(quotes..token.len().saturating_sub(quotes)).unwrap_or_default();
    let (is_char, multi) = (kind == TokenKind::Char, kind == TokenKind::MultiString);
    let mut out = Vec::with_capacity(inner.len());
    let mut i = 0;
    while i < inner.len() {
        match inner[i] {
            b'\\' if inner.get(i + 1) == Some(&b'u') => {
                let close =
                    inner[i..].iter().position(|&b| b == b'}').map_or(inner.len(), |k| i + k);
                let digits = inner.get(i + 3..close).unwrap_or_default();
                code_point(&mut out, int_value(&[b"0x", digits].concat()));
                i = close + 1;
                continue;
            }
            b'\\' => out.extend_from_slice(&inner[i..(i + 2).min(inner.len())]),
            b'\'' if !is_char => out.extend_from_slice(b"\\'"),
            b'"' if is_char => out.extend_from_slice(b"\\\""),
            b'\n' if multi => out.extend_from_slice(b"\\n"),
            b'\r' if multi => out.extend_from_slice(b"\\r"),
            b => out.push(b),
        }
        i += if inner[i] == b'\\' { 2 } else { 1 };
    }
    out
}

/// Elm's `CodePoint` chunk: `\uXXXX` in upper-case hex below 0xFFFF, else a UTF-16 surrogate
/// pair, computed with a floor division, so 0xFFFF itself becomes `퟿\uDFFF` (logged in
/// `docs/elm-legacy-decisions.md`).
fn code_point(out: &mut Vec<u8>, code: i64) {
    let mut unit = |u: i64| {
        out.extend_from_slice(b"\\u");
        for shift in [12, 8, 4, 0] {
            out.push(b"0123456789ABCDEF"[((u >> shift) & 0xF) as usize]);
        }
    };
    if code < 0xFFFF {
        unit(code);
    } else {
        let v = code - 0x10000;
        unit(v.div_euclid(0x400) + 0xD800);
        unit(v.rem_euclid(0x400) + 0xDC00);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(token: &str, kind: TokenKind) -> String {
        String::from_utf8(text(token.as_bytes(), kind)).unwrap()
    }

    #[test]
    fn ints_wrap_and_hex_equals_decimal() {
        assert_eq!(int_value(b"0"), 0);
        assert_eq!(int_value(b"16"), int_value(b"0x10"));
        assert_eq!(int_value(b"0xFF"), 255);
        assert_eq!(int_value(b"9223372036854775807"), i64::MAX);
        assert_eq!(int_value(b"9223372036854775808"), i64::MIN);
    }

    #[test]
    fn text_is_what_elms_parser_keeps() {
        use TokenKind::{Char, MultiString, String as Str};
        assert_eq!(t(r#""it's""#, Str), r"it\'s");
        assert_eq!(t(r#""it\'s""#, Str), r"it\'s");
        assert_eq!(t(r#""a\nb\t\\""#, Str), r"a\nb\t\\");
        assert_eq!(t(r#""\u{00041}""#, Str), r"\u0041");
        assert_eq!(t(r#""\u{0041}""#, Str), r"\u0041");
        assert_eq!(t(r#""\u{1F600}""#, Str), r"\uD83D\uDE00");
        assert_eq!(t(r#""\u{FFFF}""#, Str), r"\uD7FF\uDFFF");
        assert_eq!(t(r#""\u{FFFE}""#, Str), r"\uFFFE");
        assert_eq!(t("\"\"\"a\nb\rc\"d'\"\"\"", MultiString), r#"a\nb\rc"d\'"#);
        assert_eq!(t("'\"'", Char), r#"\""#);
        assert_eq!(t(r#"'\"'"#, Char), r#"\""#);
        assert_eq!(t("'A'", Char), "A");
        assert_eq!(t(r"'\u{0041}'", Char), r"\u0041");
        assert_eq!(t(r"'\''", Char), r"\'");
        assert_eq!(t("'é'", Char), "é");
        assert_eq!(t(r#""""#, Str), "");
    }
}

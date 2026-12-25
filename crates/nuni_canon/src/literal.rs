//! Literal values as Elm's parser builds them (`Parse/Number.hs`, `Parse/String.hs`,
//! `Elm/String.hs` `fromChunks`), for patterns and expressions alike. Exhaustiveness compares
//! pattern literals, so two are equal exactly when Elm's are: `'A'` and `'\u{0041}'` differ,
//! `"it's"` and `"it\'s"` do not; an expression literal's text is then decoded
//! (`nuni_ir::literal::decode`). The lexer has checked each token; on one it rejected, the
//! result is merely some value.

use nuni_syntax::TokenKind;

/// An `Int` token's value: decimal digits accumulated in a wrapping 64-bit `Int`, as Elm's
/// `chompInt` does, or `0x` hex digits (the lexer ends a hex literal before it wraps).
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

/// A `Char`, `String` or `MultiString` token's text as Elm keeps it: what is written between
/// the quotes, escapes as written, except that `\u{…}` becomes `\uXXXX` (two of them for a
/// code point of 0xFFFF or more), a `'` in a string and a `"` in a char gain a backslash, and
/// a raw newline or carriage return in a `"""` string becomes `\n` or `\r`. Appended to `out`.
pub(crate) fn text(token: &[u8], kind: TokenKind, out: &mut Vec<u8>) {
    let quotes = if kind == TokenKind::MultiString { 3 } else { 1 };
    let inner = token.get(quotes..token.len().saturating_sub(quotes)).unwrap_or_default();
    let (is_char, multi) = (kind == TokenKind::Char, kind == TokenKind::MultiString);
    let kept = |b: u8| match b {
        b'\\' => false,
        b'\'' => is_char,
        b'"' => !is_char,
        b'\n' | b'\r' => !multi,
        _ => true,
    };
    let mut i = 0;
    while i < inner.len() {
        let end = inner[i..].iter().position(|&b| !kept(b)).map_or(inner.len(), |k| i + k);
        if end > i {
            out.extend_from_slice(&inner[i..end]);
            i = end;
            continue;
        }
        let b = inner[i];
        match b {
            b'\\' if inner.get(i + 1) == Some(&b'u') => {
                let close =
                    inner[i..].iter().position(|&b| b == b'}').map_or(inner.len(), |k| i + k);
                let digits = inner.get(i + 3..close).unwrap_or_default();
                code_point(out, int_value(&[b"0x", digits].concat()));
                i = close + 1;
                continue;
            }
            b'\\' => out.extend_from_slice(&inner[i..(i + 2).min(inner.len())]),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            quote @ (b'\'' | b'"') => out.extend([b'\\', quote]),
            _ => unreachable!("`kept` keeps every other byte"),
        }
        i += if b == b'\\' { 2 } else { 1 };
    }
}

/// Elm's `CodePoint` chunk: `\uXXXX` in upper-case hex below 0xFFFF, else a UTF-16 surrogate
/// pair, computed with a floor division, so 0xFFFF itself becomes `\uD7FF\uDFFF` (logged in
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
        let mut out = Vec::new();
        text(token.as_bytes(), kind, &mut out);
        String::from_utf8(out).unwrap()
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

    /// The bytes a literal token denotes, through `text` and the decoder, as canonicalization
    /// computes them.
    fn d(token: &str, kind: TokenKind) -> Vec<u8> {
        let (mut es, mut out) = (Vec::new(), Vec::new());
        text(token.as_bytes(), kind, &mut es);
        nuni_ir::literal::decode(&es, &mut out);
        out
    }

    #[test]
    fn every_elm_escape_decodes_to_its_character() {
        assert_eq!(d(r#""\n\r\t\"\'\\""#, TokenKind::String), b"\n\r\t\"'\\");
        assert_eq!(d(r#""it's \u{0041}""#, TokenKind::String), b"it's A");
        assert_eq!(d(r"'\''", TokenKind::Char), b"'");
        assert_eq!(d("'\"'", TokenKind::Char), b"\"");
        assert_eq!(d(r#"'\"'"#, TokenKind::Char), b"\"");
        assert_eq!(d("\"\"\"a\nb\rc\"d'\\t\"\"\"", TokenKind::MultiString), b"a\nb\rc\"d'\t");
    }

    #[test]
    fn an_astral_code_point_is_its_utf8_however_spelled() {
        let emoji = "😀".as_bytes();
        assert_eq!(d("\"😀\"", TokenKind::String), emoji);
        assert_eq!(d(r#""\u{1F600}""#, TokenKind::String), emoji);
        assert_eq!(d(r#""\u{D83D}\u{DE00}""#, TokenKind::String), emoji);
        assert_eq!(d(r"'\u{1F600}'", TokenKind::Char), emoji);
    }

    #[test]
    fn a_lone_surrogate_and_ffff_keep_elms_code_units() {
        // WTF-8 by hand: U+D800 is ED A0 80. Elm splits U+FFFF into U+D7FF (an ordinary code
        // point, ED 9F BF) and a lone U+DFFF (ED BF BF) (`code_point`).
        assert_eq!(d(r#""\u{D800}""#, TokenKind::String), [0xED, 0xA0, 0x80]);
        assert_eq!(d(r#""\u{FFFF}""#, TokenKind::String), [0xED, 0x9F, 0xBF, 0xED, 0xBF, 0xBF]);
        assert_eq!(d(r#""\u{FFFE}""#, TokenKind::String), "\u{FFFE}".as_bytes());
    }
}

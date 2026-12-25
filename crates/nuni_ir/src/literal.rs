//! Literal text: [`decode`], the one decoder from the `ES.String` text Elm's parser keeps (`Parse/String.hs`,
//! `Elm/String.hs`) to the bytes a string or char literal denotes.
//!
//! Elm strings are UTF-16, and a literal may hold a lone surrogate (`"\u{D800}"`). The decoder
//! writes WTF-8 (Simon Sapin, "The WTF-8 encoding", 2014): generalized UTF-8, in which an
//! adjacent high and low surrogate pair is one 4-byte sequence and a lone surrogate the 3-byte
//! sequence of its code unit.

/// Appends to `out` the WTF-8 bytes `es` denotes: `es` is a literal's text as Elm's parser
/// keeps it (`nuni_canon`'s `literal::text`), escapes as written except `\u{…}`, which is
/// `\uXXXX` per UTF-16 code unit. Elm's escapes are `\n`, `\r`, `\t`, `\"`, `\'`, `\\` and
/// `\u` (`Parse/String.hs`, `eatEscape`); any other escaped byte, from a token the lexer
/// rejected, stands for itself.
pub fn decode(es: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < es.len() {
        let end = es[i..].iter().position(|&b| b == b'\\').map_or(es.len(), |k| i + k);
        if end > i {
            out.extend_from_slice(&es[i..end]);
            i = end;
            continue;
        }
        if let Some(unit) = unit_at(es, i) {
            match unit_at(es, i + 6) {
                Some(low) if is_high(unit) && is_low(low) => {
                    push_code_point(out, 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00));
                    i += 12;
                }
                _ => {
                    push_code_point(out, unit);
                    i += 6;
                }
            }
            continue;
        }
        out.push(match es.get(i + 1) {
            Some(b'n') => b'\n',
            Some(b'r') => b'\r',
            Some(b't') => b'\t',
            Some(&b) => b,
            None => b'\\',
        });
        i += 2;
    }
}

/// The UTF-16 code unit of the `\uXXXX` escape at `i`, if there is one.
fn unit_at(es: &[u8], i: usize) -> Option<u32> {
    let [b'\\', b'u', digits @ ..] = es.get(i..i + 6)? else { return None };
    digits.iter().try_fold(0, |n, &d| Some((n << 4) | (d as char).to_digit(16)?))
}

fn is_high(unit: u32) -> bool {
    (0xD800..0xDC00).contains(&unit)
}

fn is_low(unit: u32) -> bool {
    (0xDC00..0xE000).contains(&unit)
}

/// Generalized UTF-8: UTF-8's encoding of any code point up to 0x10FFFF, surrogates included.
fn push_code_point(out: &mut Vec<u8>, c: u32) {
    let continuation = |shift: u32| 0x80 | ((c >> shift) & 0x3F) as u8;
    match c {
        0..0x80 => out.push(c as u8),
        0x80..0x800 => out.extend([0xC0 | (c >> 6) as u8, continuation(0)]),
        0x800..0x10000 => {
            out.extend([0xE0 | (c >> 12) as u8, continuation(6), continuation(0)]);
        }
        _ => {
            out.extend([0xF0 | (c >> 18) as u8, continuation(12), continuation(6), continuation(0)])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Texts;

    fn decoded(es: &str) -> Vec<u8> {
        let mut out = Vec::new();
        decode(es.as_bytes(), &mut out);
        out
    }

    #[test]
    fn each_elm_escape_denotes_its_character() {
        let table = [
            (r"\n", "\n"),
            (r"\r", "\r"),
            (r"\t", "\t"),
            (r#"\""#, "\""),
            (r"\'", "'"),
            (r"\\", "\\"),
            (r"\u0041", "A"),
            (r"\u00E9", "é"),
            (r"\u20AC", "€"),
            (r"a\\nb", "a\\nb"),
            ("plain é", "plain é"),
            ("", ""),
        ];
        for (es, text) in table {
            assert_eq!(decoded(es), text.as_bytes(), "{es}");
        }
    }

    #[test]
    fn a_surrogate_pair_is_one_code_point() {
        assert_eq!(decoded(r"\uD83D\uDE00"), "😀".as_bytes());
        assert_eq!(decoded(r"x\uDBFF\uDFFFy"), "x\u{10FFFF}y".as_bytes());
    }

    #[test]
    fn a_lone_surrogate_is_its_three_byte_sequence() {
        // WTF-8's bytes for U+D83D and U+DE00, computed by hand: 1110_1101 10_100000 10_111101
        // and 1110_1101 10_111000 10_000000.
        let (high, low) = ([0xED, 0xA0, 0xBD], [0xED, 0xB8, 0x80]);
        assert_eq!(decoded(r"\uD83D"), high);
        assert_eq!(decoded(r"\uDE00"), low);
        assert_eq!(decoded(r"\uDE00\uD83D"), [low, high].concat());
        assert_eq!(decoded(r"\uD83D\uD83D"), [high, high].concat());
        assert_eq!(decoded(r"\uD83Dx\uDE00"), [&high[..], b"x", &low].concat());
    }

    #[test]
    fn a_rejected_tokens_text_decodes_to_some_value() {
        assert_eq!(decoded(r"\q"), b"q");
        assert_eq!(decoded("a\\"), b"a\\");
        assert_eq!(decoded(r"\u12"), b"u12");
        assert_eq!(decoded(r"\uD83D\uZZZZ"), [&[0xED, 0xA0, 0xBD][..], b"uZZZZ"].concat());
    }

    #[test]
    fn texts_keeps_each_entry_apart() {
        let mut texts = Texts::<u32>::default();
        assert_eq!(texts.push(b"ab"), 0);
        assert_eq!(texts.push(b""), 1);
        assert_eq!(texts.push_with(|b| b.push(b'c')), 2);
        assert_eq!([texts.get(0), texts.get(1), texts.get(2)], [&b"ab"[..], b"", b"c"]);
        assert_eq!(texts.len(), 3);
    }
}

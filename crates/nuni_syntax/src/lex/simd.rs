//! The `std::simd` twin of the lexer's scans (architecture D4): each 64-byte block is
//! classified into a `u64` bitmask of the bytes that end a run, and the run ends at the mask's
//! `trailing_zeros`. It must agree with [`super::Scalar`] on every input (I4), which the
//! `lex_simd_vs_scalar` fuzz target and the corpus test check.
//!
//! The classes are: spaces (` `, `\r`); newline; a block comment's interesting bytes (`{`,
//! `-`, tab); ASCII name characters (`A`–`Z`, `a`–`z`, `0`–`9`, `_`); and a string's
//! interesting bytes (`"`, `\`, newline, UTF-8 start bytes). Loads start at any `i < len`; the source's zero
//! padding ([`crate::PADDING`] bytes) keeps them in bounds, and a stop found at or beyond `len`
//! is clamped to `len`. No `unsafe` is needed.

use std::simd::cmp::{SimdPartialEq, SimdPartialOrd};
use std::simd::u8x64;

use super::Scan;

/// The `std::simd` scans.
pub(crate) struct Simd;

#[inline(always)]
fn block(p: &[u8], i: usize) -> u8x64 {
    u8x64::from_slice(&p[i..i + 64])
}

/// The first index from `i` whose byte is in the stop set `stops`, or `len`.
#[inline(always)]
fn find(p: &[u8], len: usize, mut i: usize, stops: impl Fn(u8x64) -> u64) -> usize {
    while i < len {
        let mask = stops(block(p, i));
        if mask != 0 {
            return (i + mask.trailing_zeros() as usize).min(len);
        }
        i += 64;
    }
    len
}

#[inline(always)]
fn eq(v: u8x64, b: u8) -> u64 {
    v.simd_eq(u8x64::splat(b)).to_bitmask()
}

#[inline(always)]
fn in_range(v: u8x64, lo: u8, hi: u8) -> u64 {
    (v.simd_ge(u8x64::splat(lo)) & v.simd_le(u8x64::splat(hi))).to_bitmask()
}

impl Scan for Simd {
    fn spaces_end(p: &[u8], len: usize, i: usize) -> usize {
        find(p, len, i, |v| !(eq(v, b' ') | eq(v, b'\r')))
    }

    fn line_end(p: &[u8], len: usize, i: usize) -> usize {
        find(p, len, i, |v| eq(v, b'\n'))
    }

    fn comment_next(p: &[u8], len: usize, i: usize) -> usize {
        find(p, len, i, |v| eq(v, b'{') | eq(v, b'-') | eq(v, b'\t'))
    }

    fn ascii_ident_end(p: &[u8], len: usize, i: usize) -> usize {
        find(p, len, i, |v| {
            !(in_range(v, b'a', b'z')
                | in_range(v, b'A', b'Z')
                | in_range(v, b'0', b'9')
                | eq(v, b'_'))
        })
    }

    fn string_next(p: &[u8], len: usize, i: usize) -> usize {
        find(p, len, i, |v| {
            eq(v, b'"') | eq(v, b'\\') | eq(v, b'\n') | v.simd_ge(u8x64::splat(0xC0)).to_bitmask()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Scalar, Scan};
    use super::Simd;
    use crate::SourceText;

    /// Every scan agrees with the scalar one at every start, on inputs that straddle 64-byte
    /// blocks and end inside a block.
    #[test]
    fn scans_agree_with_scalar() {
        let mut rng = nuni_base::rng::SplitMix64::new(7);
        let alphabet = b" \r\n\t{-}\"\\_aZ09.\x00\xc3\xa9";
        for len in [0usize, 1, 63, 64, 65, 127, 128, 200] {
            for _ in 0..20 {
                let bytes: Vec<u8> =
                    (0..len).map(|_| alphabet[rng.below(alphabet.len())]).collect();
                let text = SourceText::new(bytes).unwrap();
                let (p, n) = (text.padded(), text.bytes().len());
                for i in 0..n {
                    assert_eq!(Simd::spaces_end(p, n, i), Scalar::spaces_end(p, n, i));
                    assert_eq!(Simd::line_end(p, n, i), Scalar::line_end(p, n, i));
                    assert_eq!(Simd::comment_next(p, n, i), Scalar::comment_next(p, n, i));
                    assert_eq!(Simd::ascii_ident_end(p, n, i), Scalar::ascii_ident_end(p, n, i));
                    assert_eq!(Simd::string_next(p, n, i), Scalar::string_next(p, n, i));
                }
            }
        }
    }
}

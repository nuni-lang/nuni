//! A fast, non-cryptographic hasher for compiler-internal tables.
//!
//! The algorithm is the "Fx" hash used by rustc and Firefox: each word is folded into the
//! state with a rotate, xor and multiply by a fixed odd constant. The multiply leaves the
//! entropy in the *high* bits: tables of our own take their slot from the top bits (see
//! `interner::home_slot`), never from `hash & mask`.
//!
//! `FxHashMap` (over `std::collections::HashMap`, which does take slots from the low bits) is
//! safe for the keys the frontend uses: small dense integers (IDs, symbols), whose low bits
//! vary, and structural type nodes, which hash several words. It is **not** safe for keys
//! that differ only in their high bits (such as `n << 40`): those share their low hash bits
//! and collide. Fx is not resistant to adversarial collisions either; that is acceptable for
//! compiler-internal tables keyed by source names.
//!
//! Reference: rustc-hash (<https://github.com/rust-lang/rustc-hash>), the original FxHasher.

use std::hash::{BuildHasherDefault, Hasher};

const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

/// The Fx hasher. Use through [`FxBuildHasher`] or the [`FxHashMap`] alias.
#[derive(Default, Clone, Copy)]
pub struct FxHasher {
    hash: u64,
}

impl FxHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(SEED);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, rest) = bytes.as_chunks::<8>();
        for chunk in chunks {
            self.add(u64::from_le_bytes(*chunk));
        }
        if !rest.is_empty() {
            let mut buf = [0u8; 8];
            buf[..rest.len()].copy_from_slice(rest);
            // Fold the length in so that "a" and "a\0" hash differently.
            self.add(u64::from_le_bytes(buf) ^ ((rest.len() as u64) << 56));
        }
    }

    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(u64::from(i));
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(u64::from(i));
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }
}

/// A [`std::hash::BuildHasher`] producing [`FxHasher`]s.
pub type FxBuildHasher = BuildHasherDefault<FxHasher>;

/// A `HashMap` using [`FxHasher`].
pub type FxHashMap<K, V> = std::collections::HashMap<K, V, FxBuildHasher>;

/// A `HashSet` using [`FxHasher`].
pub type FxHashSet<K> = std::collections::HashSet<K, FxBuildHasher>;

/// Hashes a byte string with [`FxHasher`].
#[inline]
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = FxHasher::default();
    h.write(bytes);
    h.finish()
}

/// FNV-1a, 64-bit: a hash whose values are fixed (FxHasher's may change between versions), for
/// keys that persist (a cache directory, a recorded value in a test).
#[derive(Clone, Copy, Debug)]
pub struct Fnv1a(u64);

impl Default for Fnv1a {
    fn default() -> Self {
        Fnv1a(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv1a {
    /// Hashes `bytes` in.
    pub fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// The hash so far.
    pub fn finish(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_has_its_published_values() {
        let of = |b: &[u8]| {
            let mut h = Fnv1a::default();
            h.write(b);
            h.finish()
        };
        assert_eq!(of(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(of(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn distinguishes_trailing_zero_bytes() {
        assert_ne!(hash_bytes(b"a"), hash_bytes(b"a\0"));
        assert_ne!(hash_bytes(b""), hash_bytes(b"\0"));
    }

    #[test]
    fn is_deterministic() {
        assert_eq!(hash_bytes(b"Html.Attributes"), hash_bytes(b"Html.Attributes"));
    }
}

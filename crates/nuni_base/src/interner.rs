//! The symbol interner: deterministic IDs for every name in a session.
//!
//! Names are interned in two steps, so that the parallel phase needs no locks and the IDs
//! do not depend on thread scheduling (architecture: Symbols, I12):
//!
//! 1. **Phase 1, parallel.** Each file interns its names into its own [`LocalInterner`],
//!    which borrows the source text and assigns file-local IDs in first-occurrence order.
//! 2. **Phase 2, serial.** The driver merges the local tables into the session
//!    [`Interner`] in sorted (package, module) order. [`Interner::merge`] returns a
//!    [`Remap`] from local to global IDs. The same name always gets the same [`Symbol`].
//!
//! After phase 2 the interner is only read, through `&Interner`, so analysis cannot intern
//! (the borrow checker enforces it). A later serial merge, for fuzzing against prebuilt
//! interfaces or for incremental checking, appends new IDs and never changes existing ones.
//!
//! Both tables are open-addressing hash tables with linear probing over `u32` slots, storing
//! the entry index plus one (zero is empty). Strings live in one contiguous buffer.
//!
//! **I12.** No output may depend on the numeric order of symbols. [`Interner::with_seed`]
//! builds an interner that inserts a seeded number of junk strings first and merges each
//! local table in a seeded shuffled order, so a test can diff outputs across two seeds.
//! Well-known names keep their fixed IDs in every mode.

use crate::hash::hash_bytes;
use crate::rng::SplitMix64;

/// An interned name. Compare and hash freely; never order by it in user-visible output.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct Symbol(u32);

/// The symbol of a name the source does not give one (a nameless declaration, `(..)`): never
/// in the interner.
pub const NO_NAME: Symbol = Symbol::from_raw(u32::MAX);

impl Symbol {
    /// The raw ID.
    #[inline]
    pub fn as_u32(self) -> u32 {
        self.0
    }

    /// Rebuilds a symbol from [`Symbol::as_u32`] output (for IDs stored in flat arrays, such
    /// as a syntax tree's remapped name symbols). Never invent raw values.
    #[inline]
    pub const fn from_raw(raw: u32) -> Self {
        Symbol(raw)
    }
}

/// A file-local name ID, valid only with the [`LocalInterner`] that issued it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct LocalSym(u32);

impl LocalSym {
    /// The raw ID.
    #[inline]
    pub fn as_u32(self) -> u32 {
        self.0
    }

    /// Rebuilds a local ID from [`LocalSym::as_u32`] output.
    #[inline]
    pub fn from_u32(raw: u32) -> Self {
        LocalSym(raw)
    }
}

macro_rules! well_known {
    ($($name:ident = $text:literal),* $(,)?) => {
        /// The names every session pre-interns, in ID order.
        const WELL_KNOWN: &[&str] = &[$($text),*];

        #[allow(non_upper_case_globals, missing_docs)]
        impl Symbol {
            well_known!(@consts 0u32; $($name),*);
        }
    };
    (@consts $n:expr; $name:ident $(, $rest:ident)*) => {
        pub const $name: Symbol = Symbol($n);
        well_known!(@consts $n + 1u32; $($rest),*);
    };
    (@consts $n:expr;) => {};
}

well_known! {
    ELM = "elm",
    CORE = "core",
    BASICS = "Basics",
    LIST = "List",
    MAYBE = "Maybe",
    RESULT = "Result",
    STRING = "String",
    CHAR = "Char",
    INT = "Int",
    FLOAT = "Float",
    BOOL = "Bool",
    TRUE = "True",
    FALSE = "False",
    NUMBER = "number",
    EQ = "Eq",
    ORD = "Ord",
    NUM = "Num",
    CODEC = "Codec",
    ENCODE = "Encode",
    DECODE = "Decode",
    AND_THEN = "andThen",
    MAIN = "main",
    PLATFORM = "Platform",
    PLATFORM_CMD = "Platform.Cmd",
    PLATFORM_SUB = "Platform.Sub",
    CMD = "Cmd",
    SUB = "Sub",
    TASK = "Task",
    ROUTER = "Router",
    NEVER = "Never",
}

/// The home slot of `hash` in a power-of-two table of `len` slots.
///
/// Fx hashing ends with a multiply, so its entropy is in the *high* bits; the low bits of
/// short keys depend on little more than their first byte. Taking the top `log2(len)` bits
/// (Fibonacci hashing; Knuth, TAOCP vol. 3, §6.4) spreads names that share a prefix.
#[inline]
fn home_slot(hash: u64, len: usize) -> usize {
    debug_assert!(len.is_power_of_two() && len >= 2);
    (hash >> (64 - len.trailing_zeros())) as usize
}

/// Finds the slot for `hash` whose entry satisfies `eq`, or the empty slot to insert at.
#[inline]
fn probe(table: &[u32], hash: u64, mut eq: impl FnMut(u32) -> bool) -> (usize, Option<u32>) {
    let mask = table.len() - 1;
    let mut slot = home_slot(hash, table.len());
    loop {
        match table[slot] {
            0 => return (slot, None),
            stored => {
                let entry = stored - 1;
                if eq(entry) {
                    return (slot, Some(entry));
                }
            }
        }
        slot = (slot + 1) & mask;
    }
}

/// Rebuilds `table` at twice its size from the per-entry hashes.
fn grow(table: &mut Vec<u32>, hashes: &[u64]) {
    let mut bigger = vec![0u32; table.len() * 2];
    let mask = bigger.len() - 1;
    for (entry, &h) in hashes.iter().enumerate() {
        let mut slot = home_slot(h, bigger.len());
        while bigger[slot] != 0 {
            slot = (slot + 1) & mask;
        }
        bigger[slot] = entry as u32 + 1;
    }
    *table = bigger;
}

/// A file-local interner that borrows its strings from the source text.
#[derive(Clone, Debug)]
pub struct LocalInterner<'s> {
    strs: Vec<&'s str>,
    hashes: Vec<u64>,
    table: Vec<u32>,
}

impl Default for LocalInterner<'_> {
    fn default() -> Self {
        LocalInterner { strs: Vec::new(), hashes: Vec::new(), table: vec![0; 64] }
    }
}

impl<'s> LocalInterner<'s> {
    /// An empty table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Interns `s`, returning its local ID.
    pub fn intern(&mut self, s: &'s str) -> LocalSym {
        let h = hash_bytes(s.as_bytes());
        let (slot, found) =
            probe(&self.table, h, |e| self.hashes[e as usize] == h && self.strs[e as usize] == s);
        if let Some(e) = found {
            return LocalSym(e);
        }
        let id = u32::try_from(self.strs.len()).expect("too many names in one file");
        self.strs.push(s);
        self.hashes.push(h);
        self.table[slot] = id + 1;
        if self.strs.len() * 2 > self.table.len() {
            grow(&mut self.table, &self.hashes);
        }
        LocalSym(id)
    }

    /// The string for a local ID.
    pub fn resolve(&self, sym: LocalSym) -> &'s str {
        self.strs[sym.0 as usize]
    }

    /// The number of distinct names.
    pub fn len(&self) -> usize {
        self.strs.len()
    }

    /// Whether no names were interned.
    pub fn is_empty(&self) -> bool {
        self.strs.is_empty()
    }
}

/// Maps the IDs of one [`LocalInterner`] to session [`Symbol`]s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remap(Vec<Symbol>);

impl Remap {
    /// The global symbol for a local ID.
    #[inline]
    pub fn get(&self, local: LocalSym) -> Symbol {
        self.0[local.0 as usize]
    }
}

/// The session interner. Read-only (`&Interner`) once phase 2 ends.
#[derive(Clone, Debug)]
pub struct Interner {
    buf: String,
    /// End offset in `buf` of each entry; entry `i` starts at `ends[i - 1]` (or 0).
    ends: Vec<u32>,
    hashes: Vec<u64>,
    table: Vec<u32>,
    /// `Some` in the I12 test mode: the generator of a seeded shuffle.
    shuffle: Option<SplitMix64>,
}

impl Default for Interner {
    fn default() -> Self {
        Self::new()
    }
}

impl Interner {
    /// An interner holding only the well-known names.
    pub fn new() -> Self {
        let mut i = Interner {
            buf: String::new(),
            ends: Vec::new(),
            hashes: Vec::new(),
            table: vec![0; 1024],
            shuffle: None,
        };
        for &name in WELL_KNOWN {
            i.intern(name);
        }
        i
    }

    /// The I12 test mode: like [`Interner::new`], but with `seed`-dependent junk entries
    /// and merge order, so symbol numbers differ between seeds while names do not.
    pub fn with_seed(seed: u64) -> Self {
        let mut i = Interner::new();
        let mut rng = SplitMix64::new(seed);
        let junk = rng.below(97);
        for n in 0..junk {
            i.intern(&format!("\0junk{seed}:{n}"));
        }
        i.shuffle = Some(rng);
        i
    }

    /// Interns one name, returning its symbol.
    pub fn intern(&mut self, s: &str) -> Symbol {
        let h = hash_bytes(s.as_bytes());
        let (slot, found) = probe(&self.table, h, |e| {
            self.hashes[e as usize] == h && entry_str(&self.buf, &self.ends, e) == s
        });
        if let Some(e) = found {
            return Symbol(e);
        }
        let id = u32::try_from(self.ends.len()).expect("too many names in the session");
        self.buf.push_str(s);
        self.ends.push(u32::try_from(self.buf.len()).expect("interner buffer under 4 GiB"));
        self.hashes.push(h);
        self.table[slot] = id + 1;
        if self.ends.len() * 2 > self.table.len() {
            grow(&mut self.table, &self.hashes);
        }
        Symbol(id)
    }

    /// The symbol for `s`, if it was interned.
    pub fn get(&self, s: &str) -> Option<Symbol> {
        let h = hash_bytes(s.as_bytes());
        probe(&self.table, h, |e| {
            self.hashes[e as usize] == h && entry_str(&self.buf, &self.ends, e) == s
        })
        .1
        .map(Symbol)
    }

    /// Merges a file's local table, returning the remap for its IDs.
    pub fn merge(&mut self, local: &LocalInterner<'_>) -> Remap {
        let mut order: Vec<u32> = (0..local.len() as u32).collect();
        if let Some(rng) = self.shuffle.as_mut() {
            // Fisher–Yates with the seeded generator.
            for i in (1..order.len()).rev() {
                let j = rng.below(i + 1);
                order.swap(i, j);
            }
        }
        let mut map = vec![Symbol(0); local.len()];
        for l in order {
            map[l as usize] = self.intern(local.resolve(LocalSym(l)));
        }
        Remap(map)
    }

    /// The string of a symbol.
    #[inline]
    pub fn resolve(&self, sym: Symbol) -> &str {
        entry_str(&self.buf, &self.ends, sym.0)
    }

    /// The number of interned names, well-known ones included.
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    /// Always false: the well-known names are present from construction.
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }
}

#[inline]
fn entry_str<'a>(buf: &'a str, ends: &[u32], e: u32) -> &'a str {
    let e = e as usize;
    let start = if e == 0 { 0 } else { ends[e - 1] as usize };
    &buf[start..ends[e] as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn well_known_names_have_fixed_ids() {
        for i in [Interner::new(), Interner::with_seed(7), Interner::with_seed(8)] {
            assert_eq!(i.resolve(Symbol::BASICS), "Basics");
            assert_eq!(i.resolve(Symbol::NUM), "Num");
            assert_eq!(i.get("main"), Some(Symbol::MAIN));
        }
    }

    #[test]
    fn local_interner_dedups_in_first_occurrence_order() {
        let mut l = LocalInterner::new();
        let a = l.intern("alpha");
        let b = l.intern("beta");
        assert_eq!(l.intern("alpha"), a);
        assert_eq!((a.as_u32(), b.as_u32()), (0, 1));
        assert_eq!(l.resolve(b), "beta");
    }

    fn file_a() -> LocalInterner<'static> {
        let mut l = LocalInterner::new();
        for s in ["x", "update", "Model", "view", "x"] {
            l.intern(s);
        }
        l
    }

    fn file_b() -> LocalInterner<'static> {
        let mut l = LocalInterner::new();
        for s in ["view", "Html.Attributes", "y"] {
            l.intern(s);
        }
        l
    }

    #[test]
    fn merge_assigns_ids_in_file_then_first_occurrence_order() {
        // Hand-computed: 30 well-known names take 0..=29, then file A's names in local
        // order, then file B's new names. "view" is shared.
        assert_eq!(WELL_KNOWN.len(), 30);
        let mut i = Interner::new();
        let (a, b) = (file_a(), file_b());
        let ra = i.merge(&a);
        let rb = i.merge(&b);
        let ids = |r: &Remap, l: &LocalInterner<'_>| -> Vec<u32> {
            (0..l.len() as u32).map(|k| r.get(LocalSym(k)).as_u32()).collect()
        };
        assert_eq!(ids(&ra, &a), [30, 31, 32, 33]); // x, update, Model, view
        assert_eq!(ids(&rb, &b), [33, 34, 35]); // view, Html.Attributes, y
        assert_eq!(i.len(), 36);
    }

    #[test]
    fn adjacent_seeds_number_differently() {
        let a = file_a();
        for (s1, s2) in [(0, 1), (2, 3), (10, 11)] {
            let n1: Vec<u32> = {
                let mut i = Interner::with_seed(s1);
                let r = i.merge(&a);
                (0..a.len() as u32).map(|k| r.get(LocalSym(k)).as_u32()).collect()
            };
            let n2: Vec<u32> = {
                let mut i = Interner::with_seed(s2);
                let r = i.merge(&a);
                (0..a.len() as u32).map(|k| r.get(LocalSym(k)).as_u32()).collect()
            };
            assert_ne!(n1, n2, "seeds {s1} and {s2} give the same numbering");
        }
    }

    #[test]
    fn prefix_sharing_names_spread_over_home_slots() {
        // Names like x0..xN must not cluster: Fx's low bits would put them in a handful of
        // slots, making linear probing quadratic.
        let len = 1 << 17;
        let slots: std::collections::HashSet<usize> =
            (0..100_000).map(|n| home_slot(hash_bytes(format!("x{n}").as_bytes()), len)).collect();
        assert!(slots.len() > 60_000, "only {} distinct home slots", slots.len());
    }

    #[test]
    fn seeded_modes_differ_in_numbers_but_not_names() {
        let (a, b) = (file_a(), file_b());
        let mut s1 = Interner::with_seed(1);
        let mut s2 = Interner::with_seed(2);
        let (r1a, r1b) = (s1.merge(&a), s1.merge(&b));
        let (r2a, r2b) = (s2.merge(&a), s2.merge(&b));
        let names = |i: &Interner, r: &Remap, l: &LocalInterner<'_>| -> Vec<String> {
            (0..l.len() as u32).map(|k| i.resolve(r.get(LocalSym(k))).to_owned()).collect()
        };
        assert_eq!(names(&s1, &r1a, &a), names(&s2, &r2a, &a));
        assert_eq!(names(&s1, &r1b, &b), names(&s2, &r2b, &b));
        let nums = |r: &Remap, l: &LocalInterner<'_>| -> Vec<u32> {
            (0..l.len() as u32).map(|k| r.get(LocalSym(k)).as_u32()).collect()
        };
        assert_ne!(nums(&r1a, &a), nums(&r2a, &a), "seeds must change symbol numbers");
    }

    #[test]
    fn later_merges_append_without_changing_ids() {
        let mut i = Interner::new();
        let ra = i.merge(&file_a());
        let before: Vec<Symbol> = (0..4).map(|k| ra.get(LocalSym(k))).collect();
        let _ = i.merge(&file_b());
        let again = i.merge(&file_a());
        let after: Vec<Symbol> = (0..4).map(|k| again.get(LocalSym(k))).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn grows_past_initial_capacity() {
        let mut i = Interner::new();
        let names: Vec<String> = (0..5000).map(|n| format!("name{n}")).collect();
        let syms: Vec<Symbol> = names.iter().map(|n| i.intern(n)).collect();
        for (n, s) in names.iter().zip(&syms) {
            assert_eq!(i.resolve(*s), n);
            assert_eq!(i.get(n), Some(*s));
        }
    }
}

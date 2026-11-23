//! Identifier characters: the GHC `Data.Char` predicates that elm 0.19.1 uses
//! (`Parse/Variable.hs`), from the Unicode Character Database, checked against the oracle.
//!
//! - A lower name starts with `a`–`z` or a character for which `isLower` holds (category Ll).
//! - An upper name starts with `A`–`Z` or `isUpper` (Lu or Lt).
//! - Names continue with ASCII letters, digits and `_`, or `isAlpha` (any letter: Lu, Ll, Lt,
//!   Lm, Lo).
//!
//! The pinned elm 0.19.1 binary was built with GHC 8.4.3. `unicode-oracle` runs the oracle on
//! every non-ASCII, non-surrogate code point in each of the three positions, one module per
//! code point and thousands of modules per build (method (b) judges each module), and stores
//! the verdicts as bitsets. `unicode-tables` derives the predicates from a pinned
//! `UnicodeData.txt`, compares them with the oracle bits, and writes the lexer's range tables.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::oracle::Oracle;

/// The UCD that matches elm 0.19.1 (its GHC 8.4.3 `base` carries Unicode 7.0 tables): the
/// version and the SHA-256 of its `UnicodeData.txt`. Versions 6.3 and 8.0 both differ from the
/// oracle; 7.0.0 agrees on every non-ASCII code point.
pub const PINNED_UCD: (&str, &str) =
    ("7.0.0", "bfa3da58ea982199829e1107ac5a9a544b83100470a2d0cc28fb50ec234cb840");

/// Where an identifier character is tested.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    /// The first character of a lower name.
    LowerStart,
    /// The first character of an upper name.
    UpperStart,
    /// Any later character.
    Continue,
}

impl Class {
    /// All three.
    pub const ALL: [Class; 3] = [Class::LowerStart, Class::UpperStart, Class::Continue];

    fn name(self) -> &'static str {
        match self {
            Class::LowerStart => "lower-start",
            Class::UpperStart => "upper-start",
            Class::Continue => "continue",
        }
    }

    /// A module body that compiles exactly when `c` is in this class.
    fn probe(self, c: char) -> String {
        match self {
            Class::LowerStart => format!("{c}a =\n    1\n"),
            Class::UpperStart => format!("type alias {c}a =\n    Int\n"),
            Class::Continue => format!("a{c} =\n    1\n"),
        }
    }

    /// The GHC predicate for a general category.
    pub fn admits(self, category: &str) -> bool {
        match self {
            Class::LowerStart => category == "Ll",
            Class::UpperStart => category == "Lu" || category == "Lt",
            Class::Continue => matches!(category, "Lu" | "Ll" | "Lt" | "Lm" | "Lo"),
        }
    }
}

/// The highest code point.
pub const MAX: u32 = 0x10FFFF;

/// Whether `cp` is tested: non-ASCII and not a surrogate.
pub fn tested(cp: u32) -> bool {
    cp >= 0x80 && !(0xD800..=0xDFFF).contains(&cp) && cp <= MAX
}

/// A set of code points, one bit each.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bits(pub Vec<u64>);

impl Bits {
    fn new() -> Bits {
        Bits(vec![0; (MAX as usize + 1).div_ceil(64)])
    }
    /// Whether `cp` is in the set.
    pub fn get(&self, cp: u32) -> bool {
        self.0[cp as usize / 64] >> (cp % 64) & 1 == 1
    }
    fn set(&mut self, cp: u32) {
        self.0[cp as usize / 64] |= 1 << (cp % 64);
    }
    fn to_bytes(&self) -> Vec<u8> {
        self.0.iter().flat_map(|w| w.to_le_bytes()).collect()
    }
    fn from_bytes(b: &[u8]) -> Option<Bits> {
        let words: Vec<u64> =
            b.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
        (words.len() == Bits::new().0.len()).then_some(Bits(words))
    }
    /// Maximal ranges `(lo, hi)` (inclusive) of members.
    pub fn ranges(&self) -> Vec<(u32, u32)> {
        let mut out: Vec<(u32, u32)> = Vec::new();
        for cp in 0..=MAX {
            if self.get(cp) {
                match out.last_mut() {
                    Some((_, hi)) if *hi + 1 == cp => *hi = cp,
                    _ => out.push((cp, cp)),
                }
            }
        }
        out
    }
}

/// The general category of every code point, from `UnicodeData.txt` (ranges given by
/// `<…, First>`/`<…, Last>` pairs; unlisted code points are Cn).
pub fn categories(ucd: &str) -> Result<Vec<String>, String> {
    let mut cats = vec![String::from("Cn"); MAX as usize + 1];
    let mut first: Option<u32> = None;
    for line in ucd.lines() {
        let f: Vec<&str> = line.split(';').collect();
        if f.len() < 3 {
            continue;
        }
        let cp = u32::from_str_radix(f[0], 16).map_err(|_| format!("bad code point {}", f[0]))?;
        if f[1].ends_with(", First>") {
            first = Some(cp);
            continue;
        }
        let lo =
            if f[1].ends_with(", Last>") { first.take().ok_or("Last without First")? } else { cp };
        for c in lo..=cp {
            cats[c as usize] = f[2].to_owned();
        }
    }
    Ok(cats)
}

/// The predicate `class` as given by the categories.
pub fn from_categories(cats: &[String], class: Class) -> Bits {
    let mut b = Bits::new();
    for cp in 0..=MAX {
        if tested(cp) && class.admits(&cats[cp as usize]) {
            b.set(cp);
        }
    }
    b
}

const BATCH: u32 = 8192;

fn bits_path(root: &Path, class: Class) -> PathBuf {
    root.join("unicode").join(format!("elm-0.19.1-{}.bits", class.name()))
}

/// The oracle's verdicts for `class`, from the cache, or `None`.
pub fn cached_oracle_bits(root: &Path, class: Class) -> Option<Bits> {
    Bits::from_bytes(&std::fs::read(bits_path(root, class)).ok()?)
}

/// Runs the oracle over every tested code point in `class` and caches the verdicts.
pub fn oracle_bits(oracle: &Oracle, class: Class) -> Result<Bits, String> {
    if let Some(b) = cached_oracle_bits(&oracle.root, class) {
        return Ok(b);
    }
    let work = oracle.root.join("unicode").join("work");
    let mut bits = Bits::new();
    let cps: Vec<u32> = (0..=MAX).filter(|&c| tested(c)).collect();
    for (n, batch) in cps.chunks(BATCH as usize).enumerate() {
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(work.join("src")).map_err(|e| e.to_string())?;
        std::fs::write(
            work.join("elm.json"),
            r#"{"type":"application","source-directories":["src"],"elm-version":"0.19.1","dependencies":{"direct":{"elm/core":"1.0.5","elm/json":"1.1.3"},"indirect":{}},"test-dependencies":{"direct":{},"indirect":{}}}"#,
        )
        .map_err(|e| e.to_string())?;
        let mut modules = Vec::with_capacity(batch.len());
        for &cp in batch {
            let c = char::from_u32(cp).expect("a scalar value");
            let name = format!("U{cp:06X}");
            let text = format!("module {name} exposing (..)\n\n\n{}", class.probe(c));
            std::fs::write(work.join(format!("src/{name}.elm")), text)
                .map_err(|e| e.to_string())?;
            modules.push(format!("src/{name}.elm"));
        }
        let out = oracle
            .run_in_place(&work, &modules, Duration::from_secs(600))
            .map_err(|e| format!("batch {n}: {e}"))?;
        let rejected: std::collections::HashSet<String> = out.report["errors"]
            .as_array()
            .map(|a| a.iter().filter_map(|e| e["name"].as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        if out.exit != 0 && rejected.is_empty() {
            return Err(format!("batch {n}: elm failed without module errors: {}", out.report));
        }
        for &cp in batch {
            if !rejected.contains(&format!("U{cp:06X}")) {
                bits.set(cp);
            }
        }
        eprintln!("{}: {} of {} code points", class.name(), (n + 1) * BATCH as usize, cps.len());
    }
    let _ = std::fs::remove_dir_all(&work);
    crate::corpus::fetch::write_atomic(&bits_path(&oracle.root, class), &bits.to_bytes())?;
    Ok(bits)
}

/// Differences between two sets over the tested code points: `(cp, in_a)`.
pub fn diff(a: &Bits, b: &Bits) -> Vec<(u32, bool)> {
    (0..=MAX).filter(|&c| tested(c) && a.get(c) != b.get(c)).map(|c| (c, a.get(c))).collect()
}

/// The Rust source of `nuni_syntax/src/unicode_tables.rs`.
pub fn render_tables(source: &str, sets: &[(Class, Bits)]) -> String {
    let mut out = format!(
        "// Identifier character tables (generated by `nuni_parity unicode-tables`; do not edit).\n\
         //\n// Source: {source}. Each table lists the inclusive ranges of non-ASCII code points in\n\
         // the class, sorted; ASCII is handled by the lexer directly.\n\n"
    );
    for (class, bits) in sets {
        let name = match class {
            Class::LowerStart => "LOWER_START",
            Class::UpperStart => "UPPER_START",
            Class::Continue => "CONTINUE",
        };
        let ranges = bits.ranges();
        out.push_str(&format!(
            "/// Non-ASCII code points that may {}.\npub static {name}: [(u32, u32); {}] = [\n",
            match class {
                Class::LowerStart => "start a lower name (GHC `isLower`)",
                Class::UpperStart => "start an upper name (GHC `isUpper`)",
                Class::Continue => "continue a name (GHC `isAlpha`)",
            },
            ranges.len()
        ));
        for (lo, hi) in ranges {
            out.push_str(&format!("    (0x{lo:X}, 0x{hi:X}),\n"));
        }
        out.push_str("];\n\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_expand_first_last_ranges() {
        let ucd = "0041;LATIN CAPITAL LETTER A;Lu;0;L;;;;;N;;;;0061;\n\
                   00E9;LATIN SMALL LETTER E WITH ACUTE;Ll;0;L;;;;;N;;;;;\n\
                   4E00;<CJK Ideograph, First>;Lo;0;L;;;;;N;;;;;\n\
                   4E05;<CJK Ideograph, Last>;Lo;0;L;;;;;N;;;;;\n";
        let cats = categories(ucd).unwrap();
        assert_eq!(cats[0xE9], "Ll");
        assert!((0x4E00..=0x4E05).all(|c| cats[c] == "Lo"));
        assert_eq!(cats[0x4E06], "Cn");
        let cont = from_categories(&cats, Class::Continue);
        assert_eq!(cont.ranges(), [(0xE9, 0xE9), (0x4E00, 0x4E05)], "ASCII is not tested");
        assert_eq!(from_categories(&cats, Class::LowerStart).ranges(), [(0xE9, 0xE9)]);
        assert!(from_categories(&cats, Class::UpperStart).ranges().is_empty());
    }

    #[test]
    fn bits_round_trip_and_skip_surrogates() {
        let mut b = Bits::new();
        b.set(0x10FFFF);
        b.set(0x80);
        assert_eq!(Bits::from_bytes(&b.to_bytes()).unwrap(), b);
        assert!(!tested(0xD800) && !tested(0x7F) && tested(0x80));
    }
}

//! Identifier character classes for non-ASCII code points: GHC `Data.Char`'s `isLower`,
//! `isUpper` and `isAlpha` as built into elm 0.19.1 (`Parse/Variable.hs`). The tables are
//! generated, and checked against Elm's compiler, by a tool that ends at the tag `milestone-E4`.

#[rustfmt::skip]
mod tables {
    include!("unicode_tables.rs");
}

fn in_table(table: &[(u32, u32)], c: u32) -> bool {
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < c {
                std::cmp::Ordering::Less
            } else if lo > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Whether the non-ASCII `c` may start a lower name.
pub fn is_lower_start(c: u32) -> bool {
    in_table(&tables::LOWER_START, c)
}

/// Whether the non-ASCII `c` may start an upper name.
pub fn is_upper_start(c: u32) -> bool {
    in_table(&tables::UPPER_START, c)
}

/// Whether `s` is exactly one upper name (`Html`, `Élan`), by elm 0.19.1's name rules: what a
/// module path component must be (`A/B.nuni` is module `A.B`).
pub fn is_upper_name(s: &str) -> bool {
    let mut chars = s.chars();
    let start = chars
        .next()
        .is_some_and(|c| c.is_ascii_uppercase() || (!c.is_ascii() && is_upper_start(c as u32)));
    start
        && chars.all(|c| {
            c.is_ascii_alphanumeric() || c == '_' || (!c.is_ascii() && is_continue(c as u32))
        })
}

/// Whether the non-ASCII `c` may continue a name.
pub fn is_continue(c: u32) -> bool {
    in_table(&tables::CONTINUE, c)
}

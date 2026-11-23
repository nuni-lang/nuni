//! Identifier character classes for non-ASCII code points: GHC `Data.Char`'s `isLower`,
//! `isUpper` and `isAlpha` as built into elm 0.19.1 (`Parse/Variable.hs`). The tables are
//! generated and checked against the oracle by `nuni_parity unicode-tables`.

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

/// Whether the non-ASCII `c` may continue a name.
pub fn is_continue(c: u32) -> bool {
    in_table(&tables::CONTINUE, c)
}

//! The lexer's identifier tables against the oracle's verdicts on every non-ASCII,
//! non-surrogate code point (`nuni_parity unicode-oracle` stores them). Without the stored
//! verdicts the test skips visibly; `NUNI_REQUIRE_ORACLE=1` turns the skip into a failure.

use nuni_parity::unicode::{Class, MAX, cached_oracle_bits, tested};

#[test]
fn identifier_tables_equal_elm_on_every_code_point() {
    let root = nuni_parity::oracle::default_cache_root().expect("a cache root");
    for class in Class::ALL {
        let Some(bits) = cached_oracle_bits(&root, class) else {
            assert!(
                !nuni_parity::oracle_required_env(),
                "NUNI_REQUIRE_ORACLE=1 but no oracle bits"
            );
            eprintln!("SKIPPED: no oracle bits (run `nuni_parity unicode-oracle`)");
            return;
        };
        let nuni = match class {
            Class::LowerStart => nuni_syntax::unicode::is_lower_start,
            Class::UpperStart => nuni_syntax::unicode::is_upper_start,
            Class::Continue => nuni_syntax::unicode::is_continue,
        };
        let wrong: Vec<u32> = (0..=MAX).filter(|&c| tested(c) && nuni(c) != bits.get(c)).collect();
        assert!(
            wrong.is_empty(),
            "{class:?}: {} code points differ, first U+{:04X}",
            wrong.len(),
            wrong[0]
        );
    }
}

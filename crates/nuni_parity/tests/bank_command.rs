//! `nuni_parity::bank::make` (plan M5, Bank): it writes each program whole, as its generator
//! makes it, and a second run keeps what the first wrote. Needs the oracle.

use std::path::PathBuf;

use nuni_suite::bank::Generator;

#[test]
fn make_writes_programs_whole_and_keeps_them() {
    let Some(oracle) =
        nuni_parity::testing::oracle_or_skip(nuni_parity::oracle::default_cache_root().unwrap())
    else {
        return;
    };
    let repo = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bank-command");
    let _ = std::fs::remove_dir_all(&repo);
    // A staging directory a killed run left: cleared, never taken for a program.
    let left = repo.join("tests/bank/types/.1-0.stage-1-0");
    std::fs::create_dir_all(left.join("src")).unwrap();
    let made = nuni_parity::bank::make(&oracle, &repo, Generator::Types, 1, 3).unwrap();
    assert_eq!((made.written, made.kept, made.dropped.len()), (3, 0, 0), "{made:?}");
    assert!(made.mismatches.is_empty(), "{:?}", made.mismatches);
    assert!(!left.exists());
    for n in 0..3 {
        for (path, text) in &Generator::Types.program(1, n).modules {
            let dir = repo.join(format!("tests/bank/types/1-{n}/src"));
            assert_eq!(&std::fs::read_to_string(dir.join(path)).unwrap(), text);
        }
    }
    let again = nuni_parity::bank::make(&oracle, &repo, Generator::Types, 1, 4).unwrap();
    assert_eq!((again.written, again.kept), (1, 3), "{again:?}");
}

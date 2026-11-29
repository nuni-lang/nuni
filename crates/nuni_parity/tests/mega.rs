//! `mega` is a pure function of the corpus snapshot (plan M6, Invariants: `bench`): two
//! assemblies into fresh directories give one tree hash, the one `bench.toml` pins, with at
//! least 150,000 lines that elm 0.19.1 accepts (`build_mega` fails otherwise).

use nuni_parity::corpus::mega::{TARGET_LINES, tree_hash};

#[test]
fn mega_assembles_to_the_same_tree_twice() {
    let Some(corpus) = nuni_parity::testing::corpus_or_skip() else { return };
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mega-twice");
    let _ = std::fs::remove_dir_all(&root);
    let mut hashes = Vec::new();
    for n in ["a", "b"] {
        let dir = root.join(n);
        std::fs::create_dir_all(&dir).unwrap();
        let built = corpus.build_mega(&dir).expect("mega builds");
        assert!(built.lines >= TARGET_LINES, "{} lines", built.lines);
        hashes.push(tree_hash(&dir).unwrap());
    }
    assert_eq!(hashes[0], hashes[1], "two assemblies differ");
    let spec =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/bench.toml"))
            .unwrap();
    assert!(
        spec.contains(&format!("mega_hash = \"{}\"", hashes[0])),
        "bench.toml pins another mega"
    );
    let _ = std::fs::remove_dir_all(&root);
}

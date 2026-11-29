//! The negative suite's mutants match `parity/mutants.toml` (plan E1): the operators, the
//! generator and the corpus draw exactly the pinned mutants, without judging any. Replaces the
//! first-50 pin of milestone 5. Needs the fetched corpus.

use nuni_parity::corpus::negative::{check_mutant_manifest, parse_spec, suite_mutants};

#[test]
fn every_mutant_is_as_pinned() {
    let Some(corpus) = nuni_parity::testing::corpus_or_skip() else { return };
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec =
        parse_spec(&std::fs::read_to_string(repo.join("parity/negative.toml")).unwrap()).unwrap();
    let members = corpus.mutable_members().unwrap();
    let generated = suite_mutants(&members, &spec).unwrap();
    assert_eq!(generated.len(), spec.mutants.iter().map(|m| m.count).sum::<usize>());
    check_mutant_manifest(&repo, &generated).unwrap();
}

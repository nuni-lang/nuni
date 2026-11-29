//! The mutation operators' output is fixed (plan M5, risks): the first 50 mutants of every
//! `parity/negative.toml` line, as drawn from the corpus (member, module, bytes), hash as
//! recorded when the operators moved to `nuni_suite`. A change would invalidate the oracle's
//! cached mutant builds (hundreds of fresh Elm builds). Needs the fetched corpus.

use nuni_parity::corpus::negative::{MutantSpec, mutants, parse_spec};

/// FNV-1a, 64-bit: stable across toolchains (`DefaultHasher` is not).
fn fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// Each line's hash, `operator-seed` first.
const RECORDED: &[(&str, u64)] = &[
    ("delete-1", 0xe485c9f383fc5f19),
    ("duplicate-2", 0xa46296f741fd64ee),
    ("swap-3", 0x0b909fa67012c211),
    ("insert-4", 0x9ed1b7c38ece3b95),
    ("reindent-5", 0xbd7b254a5d3e4e07),
    ("split-join-6", 0x90f4563fc08f9a2e),
    ("comment-7", 0xbd97a9bdb69b9083),
    ("rename-8", 0x9f553ad580e4b70a),
    ("swap-case-9", 0xe221ed62d143ca9f),
    ("drop-import-10", 0xa29e34c1362f555c),
    ("drop-exposing-11", 0x84f625fe3ad482a8),
    ("duplicate-definition-12", 0x1edbc12194aec818),
    ("swap-args-13", 0x922bed47597c88e9),
    ("literal-kind-14", 0x552e19c08257ce7b),
    ("drop-field-15", 0xb902deff191062c3),
    ("wrap-list-16", 0x5024f866287e276f),
    ("drop-ctor-arg-17", 0x8056b763f9f48df6),
    ("drop-branch-18", 0x58ef7bf1e222ad80),
    ("narrow-wildcard-19", 0x0bb6c418d9859c90),
    ("repeat-branch-20", 0x07e304e865984778),
    ("subsumed-branch-21", 0x92387e2562facfc2),
];

#[test]
fn the_first_mutants_of_every_line_are_as_recorded() {
    let Some(corpus) = nuni_parity::testing::corpus_or_skip() else { return };
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec =
        parse_spec(&std::fs::read_to_string(repo.join("parity/negative.toml")).unwrap()).unwrap();
    let members = corpus.mutable_members().unwrap();
    let mut got = Vec::new();
    for ms in &spec.mutants {
        let first = MutantSpec { count: ms.count.min(50), ..ms.clone() };
        let mut h = 0xcbf2_9ce4_8422_2325;
        for m in mutants(&members, &first) {
            let (member, path, bytes) = m.unwrap();
            for part in [member.key.as_bytes(), path.as_bytes(), &bytes] {
                fnv(&mut h, part);
                fnv(&mut h, &[0]);
            }
        }
        got.push((format!("{}-{}", ms.op.name(), ms.seed), h));
    }
    let want: Vec<(String, u64)> = RECORDED.iter().map(|&(k, h)| (k.to_owned(), h)).collect();
    if want != got {
        for (k, h) in &got {
            eprintln!("    (\"{k}\", 0x{h:016x}),");
        }
    }
    assert_eq!(got, want);
}

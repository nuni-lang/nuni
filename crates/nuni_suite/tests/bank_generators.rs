//! The bank's generators, oracle-free: each program loads, and nuni's verdict on its `Main`
//! is in the generator's phases (`types`: accept or Types; `names`: accept, Imports or Names,
//! or blocked when a planted error sits in an import's path) and spread over them. The
//! oracle's verdicts are the bank's frozen headers; this checks the generators before any is
//! spent on them, and that a generator's output is a function of `(seed, n)`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use nuni_base::Phase;
use nuni_driver::{Options, Verdict, check};
use nuni_suite::bank::Generator;

fn prelude() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude")
}

/// nuni's verdicts on `Main` for programs `0..n` of `seed`, counted.
fn verdicts(g: Generator, seed: u64, n: u64) -> BTreeMap<String, usize> {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bank").join(g.name());
    let mut out = BTreeMap::new();
    for k in 0..n {
        let dir = root.join(format!("{seed}-{k}"));
        let _ = std::fs::remove_dir_all(&dir);
        g.program(seed, k).write(&dir).unwrap();
        let project = nuni_suite::load::load(&dir, &prelude()).unwrap();
        let result = check(&project, &Options { through: Phase::Main, ..Options::default() });
        let main = result.modules.iter().find(|m| m.package == project.root && m.name == "Main");
        let v = main.map_or("absent".to_owned(), |m| format!("{:?}", m.verdict));
        *out.entry(v).or_insert(0) += 1;
    }
    out
}

fn share(counts: &BTreeMap<String, usize>, keys: &[&str]) -> f64 {
    let total: usize = counts.values().sum();
    let hit: usize = keys.iter().map(|k| counts.get(*k).copied().unwrap_or(0)).sum();
    100.0 * hit as f64 / total as f64
}

#[test]
fn types_programs_are_accepted_or_rejected_at_types() {
    let counts = verdicts(Generator::Types, 1, 200);
    eprintln!("types: {counts:?}");
    let accept = format!("{:?}", Verdict::Accept);
    let types = format!("{:?}", Verdict::Reject(Phase::Types));
    let others: Vec<_> = counts.keys().filter(|k| **k != accept && **k != types).collect();
    assert!(others.is_empty(), "{counts:?}");
    assert!(share(&counts, &[&accept]) >= 25.0, "{counts:?}");
    assert!(share(&counts, &[&types]) >= 25.0, "{counts:?}");
}

#[test]
fn names_programs_are_accepted_or_rejected_at_imports_or_names() {
    let counts = verdicts(Generator::Names, 1, 200);
    eprintln!("names: {counts:?}");
    let accept = format!("{:?}", Verdict::Accept);
    let rejected = [
        format!("{:?}", Verdict::Reject(Phase::Imports)),
        format!("{:?}", Verdict::Reject(Phase::Names)),
    ];
    let others: Vec<_> = counts.keys().filter(|k| **k != accept && !rejected.contains(k)).collect();
    assert!(others.is_empty(), "{counts:?}");
    assert!(share(&counts, &[&accept]) >= 25.0, "{counts:?}");
    assert!(share(&counts, &[&rejected[0], &rejected[1]]) >= 25.0, "{counts:?}");
}

#[test]
fn mutants_spread_over_verdicts() {
    let counts = verdicts(Generator::Mutants, 1, 200);
    eprintln!("mutants: {counts:?}");
    let accept = format!("{:?}", Verdict::Accept);
    assert!(share(&counts, &[&accept]) >= 15.0, "{counts:?}");
    assert!(share(&counts, &[&accept]) <= 85.0, "{counts:?}");
}

#[test]
fn a_program_is_a_function_of_its_seed_and_number() {
    for g in Generator::ALL {
        assert_eq!(g.program(7, 3), g.program(7, 3));
        assert_ne!(g.program(7, 3), g.program(7, 4));
    }
}

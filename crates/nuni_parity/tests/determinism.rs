//! I8 and I12 on the corpus (milestone 3, checkpoint 8; milestone 4, checkpoint 7; plan E1):
//! results never depend on the thread count, nor on symbol numbering. Every corpus member and
//! the names, types and patterns strata's mutants record the same self-snapshot entries
//! (everything nuni outputs) under the six configurations of `nuni_suite::invariants`;
//! conformance and the bank are `nuni_suite`'s own test. Needs the fetched corpus.

use nuni_driver::{Options, check};
use nuni_suite::invariants::deterministic;
use nuni_suite::mutate::{Operator, Stratum};

/// The first difference across the six configurations, if any.
fn differs(project: &nuni_driver::Project) -> Option<String> {
    deterministic(project).err()
}

#[test]
fn corpus_members_and_mutants_are_deterministic() {
    let Some(members) = nuni_parity::testing::corpus_members_or_skip() else { return };
    let cache = nuni_parity::oracle::default_cache_root().unwrap().join("corpus");
    let src = cache.join("src");
    let mut problems = Vec::new();
    let mut n = 0;
    let mut seen: std::collections::BTreeMap<String, usize> = Default::default();
    for m in &members {
        let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&m.solution) };
        let Ok((project, _)) = nuni_elm_project::load_with(&m.dir, &pkgs) else { continue };
        n += 1;
        if let Some(d) = differs(&project) {
            problems.push(format!("{}: {d}", m.key));
        }
        // The names, types and patterns strata's mutants of this member, if any were made
        // (a mutant's directory is named `<operator>-<seed>-<i>`).
        let mutants = cache.join("negative/mutants").join(m.key.replace(['/', '@'], "_"));
        for e in std::fs::read_dir(&mutants).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(stratum) = Operator::ALL
                .into_iter()
                .find(|op| {
                    // `swap` is a prefix of `swap-args`: the seed's digits follow the name.
                    let seed = name.strip_prefix(op.name()).and_then(|r| r.strip_prefix('-'));
                    seed.is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
                })
                .map(Operator::stratum)
                .filter(|&s| s != Stratum::Syntax)
            else {
                continue;
            };
            let Ok((project, _)) = nuni_elm_project::load_with(&e.path(), &pkgs) else { continue };
            n += 1;
            *seen.entry(format!("{stratum:?}")).or_insert(0) += 1;
            if let Some(d) = differs(&project) {
                problems.push(format!("{} {name}: {d}", m.key));
            }
        }
    }
    // The 24-thread configuration ran workers in parallel somewhere (lesson M6: workers start
    // only when work is queued, so a small project runs one): the largest member.
    let largest = members.iter().max_by_key(|m| m.modules.len()).expect("a member");
    let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&largest.solution) };
    let (project, _) = nuni_elm_project::load_with(&largest.dir, &pkgs).expect("loads");
    let result = check(&project, &Options { threads: 24, ..Options::default() });
    let workers = result.timings.iter().map(|t| t.threads).max().unwrap_or(0);
    assert!(workers > 1, "{}: only {workers} worker under 24 threads", largest.key);
    let mutants: usize = seen.values().sum();
    eprintln!("{n} projects (mutants by stratum: {seen:?}) checked under six configurations");
    assert!(n - mutants > 1500, "only {} corpus members", n - mutants);
    // Each stratum keeps its mutants (parity/negative.toml: 500 names, 500 types, 300
    // patterns); a layout change must not drop them silently.
    for (stratum, least) in [("Names", 450), ("Types", 450), ("Patterns", 270)] {
        let got = seen.get(stratum).copied().unwrap_or(0);
        assert!(got >= least, "only {got} {stratum} mutants");
    }
    assert!(
        problems.is_empty(),
        "{} differ, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}

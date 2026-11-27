//! I8 and I12 (milestone 3, checkpoint 8; milestone 4, checkpoint 7): results never depend on
//! the thread count, nor on symbol numbering. Every corpus member, every conformance test (among
//! them `types/record-field-order.elm`, whose error depends on the order shared record fields
//! are unified in) and the names and types strata's mutants are checked through Main under six configurations (1 and 24 threads; four interner
//! seeds, which also permute the cross-file merge order), and everything observable about each
//! root module must be the same: verdict, diagnostics with messages, labels and spans,
//! inferred types and resolution digests. Needs the oracle's home (dependencies) and, for the
//! corpus and the mutants, the fetched corpus.

use std::path::{Path, PathBuf};

use nuni_driver::{Options, Project, Retain, check};

/// Everything observable about a project's root modules under `options`.
fn observe(project: &Project, options: Options) -> Vec<String> {
    let result = check(project, &options);
    let mut out = Vec::new();
    for m in result.modules.iter().filter(|m| m.package == project.root) {
        let diags: Vec<String> = m
            .diagnostics
            .iter()
            .map(|d| {
                format!(
                    "{:?} {:?} {} {:?} {:?} {}",
                    d.kind, d.phase, d.code.0, d.primary, d.labels, d.message
                )
            })
            .collect();
        out.push(format!(
            "{} {:?} {diags:?} {:?} {:?}",
            m.name,
            m.verdict,
            nuni_parity::nuni_side::module_types(m, &result.interner),
            nuni_parity::nuni_side::module_digests(m, &result),
        ));
    }
    out
}

/// 1 and 24 threads, and four interner seeds: each seed permutes the merge order, and a
/// difference between two modules' symbol order shows up only when a permutation swaps them.
fn configs() -> [Options; 6] {
    let base = Options { retain: Retain::TypedIr, ..Options::default() };
    [
        Options { threads: 1, ..base.clone() },
        Options { threads: 24, ..base.clone() },
        Options { threads: 4, interner_seed: Some(7), ..base.clone() },
        Options { threads: 1, interner_seed: Some(8), ..base.clone() },
        Options { threads: 2, interner_seed: Some(9), ..base.clone() },
        Options { threads: 1, interner_seed: Some(10), ..base },
    ]
}

/// Checks one project under every configuration; a description of the first difference.
fn differs(project: &Project) -> Option<String> {
    let [a, rest @ ..] = configs();
    let want = observe(project, a);
    for (k, o) in rest.into_iter().enumerate() {
        let got = observe(project, o);
        if got != want {
            let first = want.iter().zip(&got).find(|(x, y)| x != y);
            return Some(format!("configuration {}: {first:?}", k + 1));
        }
    }
    None
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn conformance_tests_are_deterministic() {
    let Some(oracle) =
        nuni_parity::testing::oracle_or_skip(nuni_parity::oracle::default_cache_root().unwrap())
    else {
        return;
    };
    let packages = oracle.ensure_elm_home().expect("the oracle's home").join("0.19.1/packages");
    let pkgs = nuni_elm_project::Packages { root: &packages, solution: None };
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("determinism");
    let mut problems = Vec::new();
    let mut n = 0;
    let cases = nuni_parity::conformance::test_cases(&repo().join("tests/conformance")).unwrap();
    let total = cases.len();
    for case in cases {
        let dir = match &case {
            nuni_parity::conformance::TestCase::Dir(d) => d.clone(),
            nuni_parity::conformance::TestCase::File(f) => {
                let d = scratch.join(f.file_name().unwrap());
                std::fs::create_dir_all(d.join("src")).unwrap();
                std::fs::write(d.join("elm.json"), nuni_parity::conformance::TEST_ELM_JSON)
                    .unwrap();
                std::fs::copy(f, d.join("src/Main.elm")).unwrap();
                d
            }
        };
        let project = match nuni_elm_project::load_with(&dir, &pkgs) {
            Ok((p, _)) => p,
            Err(e) => {
                problems.push(format!("{}: does not load: {e:?}", case.path().display()));
                continue;
            }
        };
        n += 1;
        if let Some(d) = differs(&project) {
            problems.push(format!("{}: {d}", case.path().display()));
        }
    }
    eprintln!("{n} of {total} conformance tests loaded");
    assert_eq!(n, total, "every conformance test loads");
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn corpus_members_and_mutants_are_deterministic() {
    let Some(members) = nuni_parity::testing::corpus_members_or_skip() else { return };
    let cache = nuni_parity::oracle::default_cache_root().unwrap().join("corpus");
    let src = cache.join("src");
    let mut problems = Vec::new();
    let (mut n, mut mutants_seen, mut types_seen) = (0, 0, 0);
    for m in &members {
        let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&m.solution) };
        let Ok((project, _)) = nuni_elm_project::load_with(&m.dir, &pkgs) else { continue };
        n += 1;
        if let Some(d) = differs(&project) {
            problems.push(format!("{}: {d}", m.key));
        }
        // The names and types strata's mutants of this member, if any were made.
        let mutants = cache.join("negative/mutants").join(m.key.replace(['/', '@'], "_"));
        for e in std::fs::read_dir(&mutants).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let names = [
                "rename-",
                "swap-case-",
                "drop-import-",
                "drop-exposing-",
                "duplicate-definition-",
            ];
            let types =
                ["swap-args-", "literal-kind-", "drop-field-", "wrap-list-", "drop-ctor-arg-"];
            let typed = types.iter().any(|p| name.starts_with(p));
            if !typed && !names.iter().any(|p| name.starts_with(p)) {
                continue;
            }
            let Ok((project, _)) = nuni_elm_project::load_with(&e.path(), &pkgs) else { continue };
            n += 1;
            mutants_seen += 1;
            types_seen += usize::from(typed);
            if let Some(d) = differs(&project) {
                problems.push(format!("{} {name}: {d}", m.key));
            }
        }
    }
    eprintln!(
        "{n} projects ({mutants_seen} mutants, {types_seen} of the types stratum) checked under \
         six configurations"
    );
    assert!(n - mutants_seen > 1500, "only {} corpus members", n - mutants_seen);
    // Each stratum keeps 500 mutants (parity/negative.toml); a layout change must not drop
    // them silently.
    assert!(mutants_seen - types_seen >= 450, "only {} names mutants", mutants_seen - types_seen);
    assert!(types_seen >= 450, "only {types_seen} types mutants");
    assert!(
        problems.is_empty(),
        "{} differ, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}

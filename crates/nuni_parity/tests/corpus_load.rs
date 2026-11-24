//! Every included corpus member loads with its dependencies (milestone 3, checkpoint 2), from
//! the corpus source cache and the manifest's solution, as `corpus check` will load them.

use nuni_elm_project::{Packages, load_with};

#[test]
fn every_member_loads_with_its_dependencies() {
    let Some(members) = nuni_parity::testing::corpus_members_or_skip() else { return };
    let root = nuni_parity::oracle::default_cache_root().unwrap().join("corpus/src");
    let (mut packages, mut modules, mut problems) = (0usize, 0usize, Vec::new());
    for m in &members {
        match load_with(&m.dir, &Packages { root: &root, solution: Some(&m.solution) }) {
            Ok((p, _)) => {
                // The root first, then one package per solved dependency.
                if p.packages.len() != m.solution.len() + 1 {
                    problems.push(format!(
                        "{}: {} packages for {} dependencies",
                        m.key,
                        p.packages.len(),
                        m.solution.len()
                    ));
                }
                packages += p.packages.len();
                modules += p.packages.iter().map(|k| k.modules.len()).sum::<usize>();
            }
            Err(e) => problems.push(format!("{}: {e}", m.key)),
        }
    }
    eprintln!("{} members load: {packages} packages, {modules} modules", members.len());
    assert!(
        problems.is_empty(),
        "{} failures, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}

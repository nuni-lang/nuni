//! Purity (plan E2): a module's analysis depends only on its own source and its imports. For
//! every conformance test and bank program, each root module the pool analyzed, or the import
//! graph decided (with notes), is analyzed again by a `Session` over the same project with the
//! root package reduced to the module's transitive imports, and must come out the same:
//! verdict, diagnostics (span offsets, kind, phase, code, message, labels) and types (the
//! self-snapshot's `type` and `expr` values). So it also checks that `Session` and the pool
//! agree. Run in the gate profile, where the driver's debug assertions are on.

use std::path::{Path, PathBuf};

use nuni_base::{DiagKind, Diagnostic, ModuleId, Phase};
use nuni_driver::{ModuleOutcome, Options, Project, Retain, Session, Verdict, check};
use nuni_suite::header::test_cases;
use nuni_suite::runner::{CHECKED_THROUGH, load_case};
use nuni_suite::snapshot::type_entries;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A diagnostic as compared: everything but the file IDs (a session module is a new file).
fn shown(d: &Diagnostic) -> String {
    let labels: Vec<String> =
        d.labels.iter().map(|(s, m)| format!("{}-{} {m}", s.start, s.end)).collect();
    format!(
        "{:?} {:?} {:?} {}-{} {} [{}]",
        d.kind,
        d.phase,
        d.code,
        d.primary.start,
        d.primary.end,
        d.message,
        labels.join("; ")
    )
}

/// Whether `m` is compared: analyzed by the pool for its verdict (not decided before analysis),
/// or decided by the import graph with notes that say why (a cycle member, a blocked module
/// that is not shadowed).
fn analyzed(m: &ModuleOutcome, root: usize) -> bool {
    m.package == root
        && !m.hidden
        && m.shadowed_by.is_none()
        && !matches!(m.verdict, Verdict::Reject(Phase::Syntax | Phase::Imports))
}

/// `project` with its root package reduced to the modules `m` reaches through root imports.
fn reduced(project: &Project, outcomes: &[ModuleOutcome], m: &ModuleOutcome) -> Project {
    let mut keep = vec![false; outcomes.len()];
    let mut stack = vec![m.id];
    while let Some(ModuleId(i)) = stack.pop() {
        let o = &outcomes[i as usize];
        if o.package != project.root || std::mem::replace(&mut keep[i as usize], true) {
            continue;
        }
        stack.extend(&o.imports);
    }
    let names: Vec<&str> =
        outcomes.iter().filter(|o| keep[o.id.0 as usize]).map(|o| o.name.as_str()).collect();
    let mut project = project.clone();
    project.packages[project.root].modules.retain(|s| names.contains(&s.name.as_str()));
    project
}

/// How many modules a purity run compared, how many of them had a closure smaller than their
/// package, and how many carry notes.
#[derive(Default)]
struct Compared {
    modules: usize,
    smaller: usize,
    noted: usize,
}

/// Purity over the tests in `dir`.
fn pure(dir: &str) -> Compared {
    let prelude = repo().join("tests/prelude");
    let cases = test_cases(&repo().join(dir)).expect("lists the tests");
    let options =
        Options { retain: Retain::TypedIr, through: CHECKED_THROUGH, ..Options::default() };
    let (mut compared, mut problems) = (Compared::default(), Vec::new());
    for case in &cases {
        let project = load_case(case, &prelude).expect("loads").project;
        let full = check(&project, &options);
        let root = project.root;
        for m in full.modules.iter().filter(|m| analyzed(m, root)) {
            let small = reduced(&project, &full.modules, m);
            let package = project.packages[root].modules.len();
            if small.packages[root].modules.len() < package {
                compared.smaller += 1;
            }
            if m.diagnostics.iter().any(|d| d.kind == DiagKind::Note) {
                compared.noted += 1;
            }
            let session = Session::new(&small, check(&small, &options));
            let bytes = m.source.bytes().to_vec();
            let out = session.analyze(bytes, root, CHECKED_THROUGH);
            compared.modules += 1;
            let at = format!("{case:?} {}", m.name);
            if out.verdict != m.verdict {
                problems.push(format!("{at}: verdict {:?} against {:?}", out.verdict, m.verdict));
                continue;
            }
            let (a, b): (Vec<String>, Vec<String>) = (
                out.diagnostics.iter().map(shown).collect(),
                m.diagnostics.iter().map(shown).collect(),
            );
            if a != b {
                problems.push(format!("{at}: diagnostics {a:#?} against {b:#?}"));
                continue;
            }
            let types = |ir: Option<&nuni_ir::TypedIr>, interner| {
                ir.map(|ir| type_entries(ir, interner)).unwrap_or_default()
            };
            let (a, b) =
                (types(out.typed.as_ref(), &out.interner), types(m.typed.as_ref(), &full.interner));
            if a != b {
                let first = a.iter().zip(&b).find(|(x, y)| x != y);
                problems.push(match first {
                    Some((x, y)) => format!("{at}: type {x:?} against {y:?}"),
                    None => format!("{at}: {} type entries against {}", a.len(), b.len()),
                });
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{} of {} differ, first: {:#?}",
        problems.len(),
        compared.modules,
        &problems[..problems.len().min(3)]
    );
    compared
}

#[test]
fn a_module_analyzed_alone_matches_the_pool() {
    let (a, b) = (pure("tests/conformance"), pure("tests/bank"));
    let (modules, smaller, noted) =
        (a.modules + b.modules, a.smaller + b.smaller, a.noted + b.noted);
    eprintln!(
        "purity: {modules} modules compared, {smaller} with a closure smaller than their \
         package, {noted} with notes"
    );
    assert!(
        smaller >= 50,
        "only {smaller} modules with a smaller closure: purity checks too little"
    );
    assert!(noted >= 5, "only {noted} modules with notes (7 at E7): purity checks too few of them");
}

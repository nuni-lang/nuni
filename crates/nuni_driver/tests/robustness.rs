//! The driver's robustness: import errors, cycles, shadowing,
//! injected panics and limits, empty and fully decided projects, and every thread count. Each
//! check runs under a timeout: the pool must drain and every module must get a verdict. I8:
//! the result never depends on the thread count.

use std::time::Duration;

use nuni_base::{DiagKind, Phase, codes};
use nuni_driver::{
    Inject, ModuleSource, Options, Package, Pool, Project, ProjectResult, Verdict, check,
};

fn module(name: &str, src: &str) -> ModuleSource {
    ModuleSource { name: name.into(), bytes: src.as_bytes().to_vec(), in_source_dir: true }
}

/// `module NAME exposing (..)`, its imports, and one definition.
fn src(name: &str, imports: &[&str], body: &str) -> String {
    let imports: String = imports.iter().map(|i| format!("import {i}\n")).collect();
    format!("module {name} exposing (..)\n\n{imports}\n\nx =\n    {body}\n")
}

fn app(modules: Vec<ModuleSource>) -> Package {
    Package { name: "app".into(), modules, ..Package::default() }
}

fn package(name: &str, exposed: &[&str], modules: Vec<ModuleSource>) -> Package {
    Package {
        name: name.into(),
        exposed: exposed.iter().map(|s| (*s).to_owned()).collect(),
        modules,
        ..Package::default()
    }
}

/// Checks under a 60 s timeout.
fn run(project: Project, options: Options) -> ProjectResult {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(check(&project, &options));
    });
    rx.recv_timeout(Duration::from_secs(60)).expect("the check did not finish: the pool hangs")
}

fn verdicts(r: &ProjectResult) -> Vec<(String, Verdict)> {
    r.modules.iter().map(|m| (m.name.clone(), m.verdict)).collect()
}

fn verdict_of(r: &ProjectResult, name: &str) -> Verdict {
    r.modules.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("no {name}")).verdict
}

fn codes_of(r: &ProjectResult, name: &str) -> Vec<u16> {
    let m = r.modules.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("no {name}"));
    m.diagnostics.iter().map(|d| d.code.0).collect()
}

/// Everything a result says, messages included, for I8 comparisons.
fn fingerprint(r: &ProjectResult) -> Vec<String> {
    r.modules
        .iter()
        .map(|m| {
            let diags: Vec<String> = m
                .diagnostics
                .iter()
                .map(|d| {
                    format!("{:?} {:?} {} {:?} {}", d.kind, d.phase, d.code.0, d.primary, d.message)
                })
                .collect();
            format!("{} {} {:?} {:?} {:?} {diags:?}", m.package, m.name, m.id, m.verdict, m.imports)
        })
        .collect()
}

#[test]
fn import_errors_cycles_and_blocking() {
    let project = Project {
        packages: vec![app(vec![
            module("Main", &src("Main", &["Ok", "Missing"], "1")),
            module("Ok", &src("Ok", &[], "1")),
            module("UsesMain", &src("UsesMain", &["Main"], "1")),
            // A cycle, a module importing it, and a cycle member that also has an import error (the
            // cycle wins).
            module("A", &src("A", &["B"], "1")),
            module("B", &src("B", &["A", "Missing"], "1")),
            module("UsesA", &src("UsesA", &["A"], "1")),
            module("Selfish", &src("Selfish", &["Selfish"], "1")),
            // Syntax errors decide first, and block importers. Its header and imports parsed, so
            // its imports are resolved: the missing one is reported too.
            module("Broken", "module Broken exposing (..)\n\nimport Missing\n\n\nx =\n"),
            module("UsesBroken", &src("UsesBroken", &["Broken"], "1")),
            // A names error blocks importers.
            module("Unbound", &src("Unbound", &[], "nope")),
            module("UsesUnbound", &src("UsesUnbound", &["Unbound"], "1")),
        ])],
        root: 0,
    };
    let r = run(project, Options::default());
    let want = [
        ("A", Verdict::ProjectError),
        ("B", Verdict::ProjectError),
        ("Broken", Verdict::Reject(Phase::Syntax)),
        ("Main", Verdict::Reject(Phase::Imports)),
        ("Ok", Verdict::Accept),
        ("Selfish", Verdict::ProjectError),
        ("Unbound", Verdict::Reject(Phase::Names)),
        ("UsesA", Verdict::Blocked),
        ("UsesBroken", Verdict::Blocked),
        ("UsesMain", Verdict::Blocked),
        ("UsesUnbound", Verdict::Blocked),
    ];
    let got = verdicts(&r);
    assert_eq!(got, want.map(|(n, v)| (n.to_owned(), v)));
    assert_eq!(codes_of(&r, "Main"), [codes::IMPORT_NOT_FOUND.0]);
    // S3: a broken module reports more than its syntax error.
    let broken = codes_of(&r, "Broken");
    assert!(broken.contains(&codes::IMPORT_NOT_FOUND.0), "{broken:?}");
    // Resolved imports are listed by id, failed ones are not.
    let main = r.modules.iter().find(|m| m.name == "Main").unwrap();
    let ok = r.modules.iter().find(|m| m.name == "Ok").unwrap();
    assert_eq!(main.imports, [ok.id]);
    // One interface per module, by id.
    assert_eq!(r.interfaces.len(), r.modules.len());
}

#[test]
fn ambiguous_shadowed_and_unreachable_modules() {
    // Root `app` depends on p1 and p2, which both expose `X`; p1 also exposes `Tuple`, which
    // the root defines too, though every module imports one of that name; p2 has a module nothing imports.
    let project = Project {
        packages: vec![
            Package {
                direct_deps: vec![1, 2],
                ..app(vec![
                    module("Main", &src("Main", &["X"], "1")),
                    module("Importer", &src("Importer", &["Tuple"], "1")),
                    // Never read: its syntax error is not reported.
                    module("Tuple", "module Tuple exposing (..)\n\n\nx =\n"),
                    // Two files of one name, from two source directories.
                    module("Twice", &src("Twice", &[], "1")),
                    module("Twice", &src("Twice", &[], "2")),
                    module("UsesTwice", &src("UsesTwice", &["Twice"], "1")),
                    // Its own, and not p1's.
                    module("P1Own", &src("P1Own", &[], "1")),
                    module("UsesOwn", &src("UsesOwn", &["P1Own"], "1")),
                    module("UsesP1", &src("UsesP1", &["P1"], "1")),
                ])
            },
            package(
                "a/p1",
                &["X", "Tuple", "P1", "P1Own"],
                vec![
                    module("X", &src("X", &[], "1")),
                    module("Tuple", &src("Tuple", &[], "1")),
                    module("P1", &src("P1", &["Inner"], "1")),
                    module("Inner", &src("Inner", &[], "1")),
                    module("P1Own", "module P1Own exposing (..)\n\n\nx =\n"),
                ],
            ),
            package(
                "b/p2",
                &["X"],
                vec![module("X", &src("X", &[], "1")), module("Unused", &src("Unused", &[], "1"))],
            ),
        ],
        root: 0,
    };
    // Through Imports: the import declarations alone decide it.
    let r = run(project, Options { through: Phase::Imports, ..Options::default() });
    assert_eq!(codes_of(&r, "Main"), [codes::IMPORT_AMBIGUOUS_FOREIGN.0]);
    assert_eq!(verdict_of(&r, "Importer"), Verdict::Reject(Phase::Imports));
    assert_eq!(codes_of(&r, "Importer"), [codes::IMPORT_AMBIGUOUS.0]);
    let shadow = r.modules.iter().find(|m| m.name == "Tuple" && m.package == 0).unwrap();
    assert_eq!((shadow.verdict, shadow.diagnostics.len()), (Verdict::Blocked, 0));
    assert_eq!(codes_of(&r, "UsesTwice"), [codes::IMPORT_AMBIGUOUS_LOCAL.0]);
    assert_eq!(verdict_of(&r, "UsesP1"), Verdict::Accept);
    assert_eq!(verdict_of(&r, "UsesOwn"), Verdict::Accept);
    // Only the dependency modules the root reaches are read: p1's P1 and Inner, not p1's X
    // and Tuple (the imports of them failed) nor anything of p2.
    let deps: Vec<(usize, &str)> =
        r.modules.iter().filter(|m| m.package != 0).map(|m| (m.package, m.name.as_str())).collect();
    assert_eq!(deps, [(1, "Inner"), (1, "P1")]);
}

#[test]
fn kernel_imports() {
    let kernel = |root_has_it: bool| {
        // Not named nuni/core, so it brings no default imports.
        let mut core = package(
            "nuni/test",
            &["Basics"],
            vec![module("Basics", &src("Basics", &["Nuni.Kernel.Basics", "Nuni.Kernel.Other"], "1"))],
        );
        core.kernel_modules = vec!["Nuni.Kernel.Basics".into()];
        let mut root = package(
            "nuni/test",
            &[],
            vec![module("Html", &src("Html", &["Basics", "Nuni.Kernel.Html"], "1"))],
        );
        root.direct_deps = vec![1];
        if root_has_it {
            root.kernel_modules = vec!["Nuni.Kernel.Html".into()];
        }
        Project { packages: vec![root, core], root: 0 }
    };
    // The root's kernel module must be one it has; a dependency's always resolve.
    let imports = || Options { through: Phase::Imports, ..Options::default() };
    let r = run(kernel(true), imports());
    assert_eq!(
        verdicts(&r),
        [("Basics".into(), Verdict::Accept), ("Html".into(), Verdict::Accept)]
    );
    let r = run(kernel(false), imports());
    assert_eq!(verdict_of(&r, "Html"), Verdict::Reject(Phase::Imports));
    // Outside kernel packages, a kernel import is not found.
    let p = Project {
        packages: vec![app(vec![module("Main", &src("Main", &["Nuni.Kernel.List"], "1"))])],
        root: 0,
    };
    assert_eq!(verdict_of(&run(p, Options::default()), "Main"), Verdict::Reject(Phase::Imports));
}

#[test]
fn injected_panics_and_limits_block_dependents_and_the_pool_drains() {
    let project = || Project {
        packages: vec![app(vec![
            module("Panics", &src("Panics", &[], "1")),
            module("Limited", &src("Limited", &[], "1")),
            module("UsesPanics", &src("UsesPanics", &["Panics"], "1")),
            module("UsesLimited", &src("UsesLimited", &["Limited"], "1")),
            module("Fine", &src("Fine", &[], "1")),
        ])],
        root: 0,
    };
    for threads in [0, 1, 3, 64] {
        let options = Options {
            threads,
            inject: Inject {
                panic: vec!["Panics".into()],
                limit: vec!["Limited".into()],
                ..Inject::default()
            },
            ..Options::default()
        };
        let r = run(project(), options);
        let want = [
            ("Fine", Verdict::Accept),
            ("Limited", Verdict::Limit),
            ("Panics", Verdict::Internal),
            ("UsesLimited", Verdict::Blocked),
            ("UsesPanics", Verdict::Blocked),
        ];
        assert_eq!(verdicts(&r), want.map(|(n, v)| (n.to_owned(), v)), "threads {threads}");
    }
}

#[test]
fn empty_and_fully_decided_projects() {
    let r = run(Project { packages: vec![app(vec![])], root: 0 }, Options::default());
    assert!(r.modules.is_empty() && r.interfaces.is_empty());
    let r = run(Project::default(), Options { threads: 8, ..Options::default() });
    assert!(r.modules.is_empty());
    // Nothing to schedule: every module is decided in phase 2.
    let project = Project {
        packages: vec![app(vec![
            module("A", &src("A", &["B"], "1")),
            module("B", &src("B", &["A"], "1")),
            module("C", "module C exposing (..)\n\n\nx =\n"),
        ])],
        root: 0,
    };
    for threads in [0, 1, 8] {
        let r = run(project.clone(), Options { threads, ..Options::default() });
        let want = [
            ("A", Verdict::ProjectError),
            ("B", Verdict::ProjectError),
            ("C", Verdict::Reject(Phase::Syntax)),
        ];
        assert_eq!(verdicts(&r), want.map(|(n, v)| (n.to_owned(), v)));
    }
}

#[test]
fn through_stops_analysis() {
    let project = Project {
        packages: vec![app(vec![
            module("Unbound", &src("Unbound", &[], "nope")),
            module("Mismatch", &src("Mismatch", &[], "1 2")),
        ])],
        root: 0,
    };
    let at = |through| {
        let r = run(
            project.clone(),
            Options { through, retain: nuni_driver::Retain::TypedIr, ..Options::default() },
        );
        (verdict_of(&r, "Unbound"), verdict_of(&r, "Mismatch"), r.modules[0].typed.is_some())
    };
    assert_eq!(at(Phase::Syntax), (Verdict::Accept, Verdict::Accept, false));
    assert_eq!(at(Phase::Imports), (Verdict::Accept, Verdict::Accept, false));
    assert_eq!(at(Phase::Names), (Verdict::Reject(Phase::Names), Verdict::Accept, true));
    assert_eq!(
        at(Phase::Main),
        (Verdict::Reject(Phase::Names), Verdict::Reject(Phase::Types), true)
    );
}

/// A project of `n` modules, each importing a few earlier ones (some later ones too, making
/// cycles), with syntax, import, names and type errors sprinkled in, plus a dependency.
fn generated(seed: u64, n: usize) -> Project {
    let mut rng = nuni_base::rng::SplitMix64::new(seed);
    let mut modules = Vec::new();
    for i in 0..n {
        let name = format!("M{i}");
        let mut imports: Vec<String> = Vec::new();
        for _ in 0..rng.below(4) {
            let j = if i > 0 && rng.below(20) > 0 { rng.below(i) } else { rng.below(n) };
            imports.push(format!("M{j}"));
        }
        if rng.below(10) == 0 {
            imports.push("Dep".into());
        }
        if rng.below(40) == 0 {
            imports.push("Missing".into());
        }
        let refs: Vec<&str> = imports.iter().map(String::as_str).collect();
        let body = match rng.below(12) {
            0 => "nope".to_owned(),
            1 => "1 2".to_owned(),
            _ => "\\a -> a".to_owned(),
        };
        let mut text = src(&name, &refs, &body);
        if rng.below(25) == 0 {
            text.push_str("\n\ny =\n");
        }
        modules.push(module(&name, &text));
    }
    Project {
        packages: vec![
            Package { direct_deps: vec![1], ..app(modules) },
            package("d/dep", &["Dep"], vec![module("Dep", &src("Dep", &[], "1"))]),
        ],
        root: 0,
    }
}

#[test]
fn results_do_not_depend_on_the_thread_count() {
    for seed in 0..6 {
        let project = generated(seed, 300);
        let one = fingerprint(&run(project.clone(), Options { threads: 1, ..Options::default() }));
        for threads in [2, 7, 24] {
            let many =
                fingerprint(&run(project.clone(), Options { threads, ..Options::default() }));
            assert_eq!(one, many, "seed {seed}, threads {threads}");
        }
        // Every verdict occurs, so the comparison covers each path through the scheduler.
        let r = run(project, Options::default());
        let kinds: std::collections::BTreeSet<String> =
            r.modules.iter().map(|m| format!("{:?}", m.verdict)).collect();
        assert!(kinds.len() >= 5, "seed {seed}: only {kinds:?}");
    }
}

#[test]
fn through_syntax_ignores_the_import_graph() {
    // Syntax errors of every module are reported whatever its imports: through Syntax, missing
    // imports, cycles, shadowing and blocking decide nothing.
    let project = Project {
        packages: vec![
            Package {
                direct_deps: vec![1],
                ..app(vec![
                    module("Main", &src("Main", &["Missing", "Broken"], "1")),
                    module("A", &src("A", &["B"], "1")),
                    module("B", &src("B", &["A"], "1")),
                    module("Broken", "module Broken exposing (..)\n\n\nx =\n"),
                    module("Tuple", "module Tuple exposing (..)\n\n\nx =\n"),
                ])
            },
            package("d/dep", &["Tuple"], vec![module("Tuple", &src("Tuple", &[], "1"))]),
        ],
        root: 0,
    };
    let r = run(project, Options { through: Phase::Syntax, ..Options::default() });
    let root: Vec<(String, Verdict)> =
        r.modules.iter().filter(|m| m.package == 0).map(|m| (m.name.clone(), m.verdict)).collect();
    let want = [
        ("A", Verdict::Accept),
        ("B", Verdict::Accept),
        ("Broken", Verdict::Reject(Phase::Syntax)),
        ("Main", Verdict::Accept),
        ("Tuple", Verdict::Accept),
    ];
    assert_eq!(root, want.map(|(n, v)| (n.to_owned(), v)));
    assert!(r.modules.iter().all(|m| m.diagnostics.iter().all(|d| d.phase == Phase::Syntax)));
}

#[test]
fn many_large_modules_parse_on_many_workers_with_the_same_result() {
    // Forty large root modules: the crawl starts several workers (I8 on that path).
    let modules: Vec<ModuleSource> = (0..40)
        .map(|i| {
            let mut text = src(&format!("M{i}"), &[], "1");
            for k in 0..2500 {
                text.push_str(&format!("\n\nv{k} =\n    \\a -> a\n"));
            }
            module(&format!("M{i}"), &text)
        })
        .collect();
    let bytes: usize = modules.iter().map(|m| m.bytes.len()).sum();
    assert!(bytes > 4 * (256 << 10), "{bytes} bytes");
    let project = Project { packages: vec![app(modules)], root: 0 };
    let one = fingerprint(&run(project.clone(), Options { threads: 1, ..Options::default() }));
    let many = fingerprint(&run(project, Options { threads: 8, ..Options::default() }));
    assert_eq!(one, many);
}

#[test]
fn a_mismatched_left_operand_has_a_well_formed_span() {
    // From `analyze_no_panic`: a binary operation is a call of its operator, whose
    // left operand comes before it; the argument's span ran from the operator back to the
    // operand's end (a debug assertion).
    let op = "module Op exposing ((|+|), plus)\n\n\ninfix left 6 (|+|) = plus\n\n\nplus : Int -> Int -> Int\nplus a b =\n    a\n\n\ntype Int\n    = Int\n";
    let main =
        "module Main exposing (..)\n\nimport Op exposing ((|+|))\n\n\nx =\n    \"s\" |+| Op.plus\n";
    let core = package("nuni/core", &["Op", "Main"], vec![module("Op", op), module("Main", main)]);
    let project = Project { packages: vec![core], root: 0 };
    let r = run(project, Options::default());
    let m = r.modules.iter().find(|m| m.name == "Main").expect("Main");
    assert_eq!(m.verdict, Verdict::Reject(Phase::Types), "{:?}", m.diagnostics);
    for d in &m.diagnostics {
        assert!(d.primary.start <= d.primary.end, "{d:?}");
    }
}

/// A syntax-broken module whose header and imports parsed: its other declarations are analyzed
/// against its imports once they finish `Accept`, never as part of the import graph, and without
/// hanging the pool.
#[test]
fn a_broken_module_is_analyzed_once_its_imports_finish() {
    // The broken item `x = 1 +` comes first; `y` misnames something, `z` mistypes.
    let broken = |name: &str, imports: &[&str]| {
        let imports: String = imports.iter().map(|i| format!("import {i}\n")).collect();
        format!(
            "module {name} exposing (..)\n\n{imports}\n\nx =\n    1 +\n\n\ny =\n    nope\n\n\nz =\n    1 \"s\"\n"
        )
    };
    let project = Project {
        packages: vec![app(vec![
            // A would-be cycle: `Loop` imports `Back`, which imports `Loop`.
            module("Loop", &broken("Loop", &["Back"])),
            module("Back", &src("Back", &["Loop"], "1")),
            // An import that is blocked: no analysis, so no Names error from `y`.
            module("OnBlocked", &broken("OnBlocked", &["Unbound"])),
            module("Unbound", &src("Unbound", &[], "nope")),
            // Imports that finish `Accept`: analyzed, every error reported.
            module("OnOk", &broken("OnOk", &["Ok"])),
            module("Ok", &src("Ok", &[], "1")),
        ])],
        root: 0,
    };
    let r = run(project, Options::default());
    assert_eq!(verdict_of(&r, "Loop"), Verdict::Reject(Phase::Syntax));
    assert_eq!(verdict_of(&r, "Back"), Verdict::Blocked);
    assert_eq!(verdict_of(&r, "OnBlocked"), Verdict::Reject(Phase::Syntax));
    assert_eq!(verdict_of(&r, "OnOk"), Verdict::Reject(Phase::Syntax));
    let phases = |name: &str| -> Vec<Phase> {
        let m = r.modules.iter().find(|m| m.name == name).unwrap();
        m.diagnostics.iter().map(|d| d.phase).collect()
    };
    assert_eq!(phases("Loop"), [Phase::Syntax], "Back did not finish Accept");
    assert_eq!(phases("OnBlocked"), [Phase::Syntax]);
    assert_eq!(phases("OnOk"), [Phase::Syntax, Phase::Names, Phase::Types]);
}

/// A broken one-module application still reaches its dependencies (as it reaches nuni/core): a
/// module only it imports is analyzed, but hidden.
#[test]
fn a_module_only_a_broken_module_reaches_is_hidden() {
    let main =
        "module Main exposing (..)\n\nimport Dep\n\n\nx =\n    1 +\n\n\nz : ()\nz =\n    Dep.x\n";
    let project = Project {
        packages: vec![
            Package { direct_deps: vec![1], ..app(vec![module("Main", main)]) },
            package("d/dep", &["Dep"], vec![module("Dep", &src("Dep", &[], "\"s\""))]),
        ],
        root: 0,
    };
    let r = run(project, Options::default());
    let dep = r.modules.iter().find(|m| m.name == "Dep").expect("Dep is read");
    assert!(dep.hidden && dep.verdict == Verdict::Accept);
    let main = r.modules.iter().find(|m| m.name == "Main").unwrap();
    assert!(!main.hidden);
    // `z : ()` against `Dep.x`, a string: found through the hidden module's interface.
    let codes: Vec<(Phase, u16, &str)> =
        main.diagnostics.iter().map(|d| (d.phase, d.code.0, d.message.as_str())).collect();
    assert!(codes.iter().any(|c| c.1 == codes::TYPE_MISMATCH.0), "{codes:?}");
}

#[test]
fn the_trace_names_four_phases_and_counts_their_work() {
    // Plan M6, timing trace: parse, resolve, analyze, finish, in order; the parse and analyze
    // jobs report busy time on at least one worker.
    let mods: Vec<ModuleSource> = (0..6)
        .map(|i| {
            let imports: Vec<String> = (0..i).map(|j| format!("M{j}")).collect();
            let imports: Vec<&str> = imports.iter().map(String::as_str).collect();
            module(&format!("M{i}"), &src(&format!("M{i}"), &imports, "1"))
        })
        .collect();
    let project = Project { packages: vec![app(mods)], root: 0 };
    for threads in [1, 4] {
        let r = run(project.clone(), Options { threads, ..Options::default() });
        let names: Vec<&str> = r.timings.iter().map(|t| t.name).collect();
        assert_eq!(names, ["parse", "resolve", "analyze", "finish"]);
        for t in [&r.timings[0], &r.timings[2]] {
            assert!(t.busy > Duration::ZERO && t.threads >= 1, "{t:?}");
        }
        assert!(
            r.timings[0].threads as usize <= threads && r.timings[2].threads as usize <= threads
        );
    }
}

/// `src`, padded past 64 KiB with a comment, so the pools start several workers for it.
fn big(name: &str, imports: &[&str], body: &str) -> ModuleSource {
    let mut text = src(name, imports, body);
    text.push_str("\n\n{- ");
    text.push_str(&"padding ".repeat(9_000));
    text.push_str("-}\n");
    module(name, &text)
}

#[test]
fn a_parse_panic_is_internal_and_blocks_its_importers() {
    // Plan M6, Scheduling: every job runs under `catch_unwind`, and the pool drains, also
    // with several workers running (the modules are large enough to start them).
    let mut mods =
        vec![big("Broken", &[], "1"), big("UsesBroken", &["Broken"], "1"), big("Fine", &[], "1")];
    for i in 0..8 {
        mods.push(big(&format!("Other{i}"), &[], "1"));
    }
    let project = Project { packages: vec![app(mods)], root: 0 };
    for threads in [1, 2, 8] {
        let inject = Inject { parse_panic: vec!["Broken".into()], ..Inject::default() };
        let r = run(project.clone(), Options { threads, inject, ..Options::default() });
        assert_eq!(verdict_of(&r, "Broken"), Verdict::Internal, "threads {threads}");
        assert_eq!(verdict_of(&r, "UsesBroken"), Verdict::Blocked, "threads {threads}");
        assert_eq!(verdict_of(&r, "Fine"), Verdict::Accept, "threads {threads}");
        assert_eq!(codes_of(&r, "Broken"), [codes::INTERNAL.0]);
        assert!(r.timings[0].threads > 1 || threads == 1, "{:?}", r.timings[0]);
    }
}

/// Whether checking `project` panics (rather than returning), within 60 s: a hang fails.
fn crashes(project: Project, options: Options) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let crashed = std::panic::catch_unwind(|| check(&project, &options)).is_err();
        let _ = tx.send(crashed);
    });
    rx.recv_timeout(Duration::from_secs(60)).expect("the check hangs")
}

/// Thirteen large modules, twelve importing one: enough work that, with 8 threads, other
/// workers wait while one module's bookkeeping panics.
fn crowd() -> Project {
    let mut mods = vec![big("A", &[], "1")];
    for i in 0..12 {
        mods.push(big(&format!("U{i}"), &["A"], "A.x"));
    }
    Project { packages: vec![app(mods)], root: 0 }
}

/// The check crashes (never hangs) with `inject`, on one thread and on eight.
fn crashes_on_any_thread_count(inject: Inject) {
    for threads in [1, 8] {
        let options = Options { threads, inject: inject.clone(), ..Options::default() };
        assert!(crashes(crowd(), options), "threads {threads}: {inject:?}");
    }
}

#[test]
fn a_panic_outside_a_crawl_job_crashes_the_check_and_never_hangs() {
    // The crawl's bookkeeping panics after one module while other workers wait for work: the
    // stop flag must end the pool, so the panic reaches the caller.
    crashes_on_any_thread_count(Inject {
        bookkeeping_panic: vec![(Pool::Crawl, "U3".into())],
        ..Inject::default()
    });
}

#[test]
fn a_panic_outside_an_analysis_crashes_the_check_and_never_hangs() {
    crashes_on_any_thread_count(Inject {
        bookkeeping_panic: vec![(Pool::Analyze, "U3".into())],
        ..Inject::default()
    });
}

#[test]
fn a_panic_in_phase_2_crashes_the_check() {
    // Phase 2 runs on the calling thread, outside both pools: its panic reaches the caller
    // directly. Kept beside the pools' cases as the third way a check can crash.
    crashes_on_any_thread_count(Inject { resolve_panic: true, ..Inject::default() });
}

#[test]
fn a_module_many_import_is_read_once() {
    // Thirty large importers reach `Common` on several workers at once: it is queued once
    // (the crawl asserts a module is never parsed twice), so it has one result.
    let mut mods = vec![module("Common", &src("Common", &[], "1"))];
    for i in 0..30 {
        mods.push(big(&format!("U{i}"), &["Common"], "Common.x"));
    }
    let project = Project { packages: vec![app(mods)], root: 0 };
    for threads in [1, 8, 24] {
        let r = run(project.clone(), Options { threads, ..Options::default() });
        assert_eq!(r.modules.iter().filter(|m| m.name == "Common").count(), 1);
        assert!(r.modules.iter().all(|m| m.verdict == Verdict::Accept), "threads {threads}");
        assert_eq!(r.modules.len(), 31);
        assert!(r.timings[0].threads > 1 || threads == 1, "{:?}", r.timings[0]);
    }
}

/// Module `name`'s notes: code, the noted text of the source, message.
fn notes_of(r: &ProjectResult, name: &str) -> Vec<(u16, String, String)> {
    let m = r.modules.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("no {name}"));
    m.diagnostics
        .iter()
        .filter(|d| d.kind == DiagKind::Note)
        .map(|d| {
            let text = &m.source.bytes()[d.primary.start as usize..d.primary.end as usize];
            (d.code.0, String::from_utf8_lossy(text).into_owned(), d.message.clone())
        })
        .collect()
}

#[test]
fn the_import_graph_notes_why_it_decided() {
    let cycle = |next: &str, size| {
        let m =
            format!("this import is part of an import cycle of {size} modules, through `{next}`");
        (codes::IMPORT_CYCLE.0, next.to_owned(), m)
    };
    let blocked = |by: &str, at: &str| {
        let m = format!("`{by}` has problems, so this module is not checked");
        (codes::BLOCKED_BY.0, at.to_owned(), m)
    };
    let project = Project {
        packages: vec![app(vec![
            // A three-module cycle A, B, C: A's first import into it is its second, C, though
            // B sorts first; C's first import is out of it.
            module("A", &src("A", &["Ok", "C", "B"], "1")),
            module("B", &src("B", &["C", "Missing"], "1")),
            module("C", &src("C", &["Ok", "A"], "1")),
            module("Ok", &src("Ok", &[], "1")),
            module("Selfish", &src("Selfish", &["Ok", "Selfish"], "1")),
            module("Broken", "module Broken exposing (..)\n\n\nx =\n"),
            module("Unbound", &src("Unbound", &[], "nope")),
            // Two failing modules, one imported twice; an accepted one between them.
            module("Uses", &src("Uses", &["Unbound", "Ok", "Broken", "Unbound as U"], "1")),
            // Blocked only through a blocked module: one note, on it.
            module("UsesUses", &src("UsesUses", &["Uses", "Ok"], "1")),
        ])],
        root: 0,
    };
    let r = run(project, Options::default());
    assert_eq!(notes_of(&r, "A"), [cycle("C", 3)]);
    assert_eq!(notes_of(&r, "B"), [cycle("C", 3)]);
    assert_eq!(codes_of(&r, "B"), [codes::IMPORT_CYCLE.0, codes::IMPORT_NOT_FOUND.0]);
    assert_eq!(notes_of(&r, "C"), [cycle("A", 3)]);
    let itself = (codes::IMPORT_CYCLE.0, "Selfish".into(), "this module imports itself".into());
    assert_eq!(notes_of(&r, "Selfish"), [itself]);
    assert_eq!(notes_of(&r, "Uses"), [blocked("Unbound", "Unbound"), blocked("Broken", "Broken")]);
    assert_eq!(notes_of(&r, "UsesUses"), [blocked("Uses", "Uses")]);
    // Notes decide nothing.
    assert_eq!(verdict_of(&r, "A"), Verdict::ProjectError);
    assert_eq!(verdict_of(&r, "Uses"), Verdict::Blocked);
    for m in ["Ok", "Broken", "Unbound"] {
        assert_eq!(notes_of(&r, m), [], "{m}");
    }
    // Through Syntax the graph decides nothing, and notes nothing.
    let project = Project {
        packages: vec![app(vec![
            module("A", &src("A", &["A"], "1")),
            module("B", &src("B", &["Broken"], "1")),
            module("Broken", "module Broken exposing (..)\n\n\nx =\n"),
        ])],
        root: 0,
    };
    let r = run(project, Options { through: Phase::Syntax, ..Options::default() });
    assert!(r.modules.iter().all(|m| m.diagnostics.iter().all(|d| d.kind != DiagKind::Note)));
}

#[test]
fn a_default_import_is_noted_at_the_header_or_the_start() {
    // A nuni/core whose `Debug` does not parse: every module outside it is blocked.
    let core_modules = [
        "Basics",
        "Char",
        "Codec",
        "Debug",
        "List",
        "Maybe",
        "Result",
        "String",
        "Tuple",
    ];
    let core = core_modules
        .iter()
        .map(|&m| match m {
            "Debug" => module(m, "module Debug exposing (..)\n\n\nx =\n"),
            _ => module(m, &src(m, &[], "1")),
        })
        .collect();
    let headerless =
        ModuleSource { name: "Main".into(), bytes: b"x =\n    1\n".to_vec(), in_source_dir: false };
    let project = Project {
        packages: vec![
            Package {
                direct_deps: vec![1],
                ..app(vec![
                    module("Header", &src("Header", &[], "1")),
                    module("Writes", &src("Writes", &["Maybe", "Debug"], "1")),
                    headerless,
                ])
            },
            package("nuni/core", &core_modules, core),
        ],
        root: 0,
    };
    let r = run(project, Options::default());
    let blocked = |at: &str| {
        let m = "`Debug` has problems, so this module is not checked".to_owned();
        (codes::BLOCKED_BY.0, at.to_owned(), m)
    };
    assert_eq!(notes_of(&r, "Header"), [blocked("Header")]);
    assert_eq!(notes_of(&r, "Writes"), [blocked("Debug")]);
    let main = r.modules.iter().find(|m| m.name == "Main").expect("the headerless module");
    let note = &main.diagnostics[..];
    assert_eq!(note.len(), 1, "{note:?}");
    assert_eq!(
        (note[0].code, note[0].primary.start, note[0].primary.end),
        (codes::BLOCKED_BY, 0, 0)
    );
}

#[test]
fn notes_on_a_long_cycle_stay_small() {
    // E7-D4: a note names the next module and the cycle's size, never its path.
    let n = 10_000;
    let modules = (0..n)
        .map(|i| {
            let name = format!("M{i}");
            module(&name, &src(&name, &[&format!("M{}", (i + 1) % n)], "1"))
        })
        .collect();
    let r = run(Project { packages: vec![app(modules)], root: 0 }, Options::default());
    for m in &r.modules {
        let [d] = &m.diagnostics[..] else { panic!("{}: {:?}", m.name, m.diagnostics) };
        assert_eq!((d.kind, d.code), (DiagKind::Note, codes::IMPORT_CYCLE), "{}", m.name);
        assert!(d.message.len() <= 80, "{}: {:?}", m.name, d.message);
    }
}

#[test]
fn every_module_not_accepted_says_why() {
    // Architecture E7: a module whose verdict is not `Accept` has a diagnostic that says why, but
    // for a shadowed one (it is never read). Projects reaching every verdict.
    let project = Project {
        packages: vec![
            Package {
                direct_deps: vec![1],
                ..app(vec![
                    module("Ok", &src("Ok", &[], "1")),
                    module("Broken", "module Broken exposing (..)\n\n\nx =\n"),
                    module("Missing", &src("Missing", &["Nowhere"], "1")),
                    module("Unbound", &src("Unbound", &[], "nope")),
                    module("Mismatch", &src("Mismatch", &[], "1 2")),
                    module(
                        "Partial",
                        &src("Partial", &[], "case 1 of\n        2 ->\n            3"),
                    ),
                    module("Main", "module Main exposing (main)\n\n\nmain =\n    ()\n"),
                    module("A", &src("A", &["B"], "1")),
                    module("B", &src("B", &["A"], "1")),
                    module("UsesA", &src("UsesA", &["A", "Broken", "Unbound"], "1")),
                    module("Panics", &src("Panics", &[], "1")),
                    module("Limited", &src("Limited", &[], "1")),
                    module("Shadow", &src("Shadow", &[], "1")),
                ])
            },
            package("a/p", &["Shadow"], vec![module("Shadow", &src("Shadow", &[], "1"))]),
        ],
        root: 0,
    };
    let options = Options {
        inject: Inject {
            panic: vec!["Panics".into()],
            limit: vec!["Limited".into()],
            ..Inject::default()
        },
        ..Options::default()
    };
    let r = run(project, options);
    let mut reached: Vec<Verdict> = r.modules.iter().map(|m| m.verdict).collect();
    reached.sort_by_key(|v| format!("{v:?}"));
    reached.dedup();
    let every = [
        Verdict::Accept,
        Verdict::Blocked,
        Verdict::Internal,
        Verdict::Limit,
        Verdict::ProjectError,
        Verdict::Reject(Phase::Imports),
        Verdict::Reject(Phase::Main),
        Verdict::Reject(Phase::Names),
        Verdict::Reject(Phase::Patterns),
        Verdict::Reject(Phase::Syntax),
        Verdict::Reject(Phase::Types),
    ];
    assert_eq!(reached, every);
    for m in &r.modules {
        if m.shadowed_by.is_some() {
            assert_eq!(m.diagnostics, [], "{}: a shadowed module has nothing to say", m.name);
        } else if m.verdict != Verdict::Accept {
            assert!(!m.diagnostics.is_empty(), "{}: {:?} with no diagnostic", m.name, m.verdict);
        }
    }
}

//! I5 through the whole pipeline: deep types built without deep syntax end in `Limit`, never
//! a crash.

use nuni_driver::{ModuleSource, Options, Package, Project, Verdict, check};

fn project(src: String) -> Project {
    Project {
        packages: vec![Package {
            name: "app".into(),
            modules: vec![ModuleSource {
                name: "Main".into(),
                bytes: src.into_bytes(),
                in_source_dir: true,
            }],
            ..Package::default()
        }],
        root: 0,
    }
}

#[test]
fn chained_definitions_deepen_types_until_the_limit() {
    // xN = \_ -> x(N-1): each definition's type wraps the previous one in an arrow.
    let mut src = String::from("module Main exposing (..)\n\n\nx0 =\n    1\n");
    for n in 1..20_000 {
        src.push_str(&format!("\n\nx{n} =\n    \\_ -> x{}\n", n - 1));
    }
    let result = check(&project(src), &Options::default());
    let m = &result.modules[0];
    assert_eq!(m.verdict, Verdict::Limit, "{:?}", m.diagnostics.first());
}

#[test]
fn short_chains_are_accepted() {
    let mut src = String::from("module Main exposing (..)\n\n\nx0 =\n    1\n");
    for n in 1..100 {
        src.push_str(&format!("\n\nx{n} =\n    \\_ -> x{}\n", n - 1));
    }
    let result = check(&project(src), &Options::default());
    assert_eq!(result.modules[0].verdict, Verdict::Accept, "{:?}", result.modules[0].diagnostics);
}

#[test]
fn types_shared_by_unification_are_walked_once() {
    // Each `sel p_i (\z -> sel z p_(i+1))` unifies p_i with p_(i+1) -> p_(i+1): the type of
    // `h` is a DAG whose tree expansion doubles per parameter. Walking it as a tree would take
    // 2^40 steps.
    let k = 40;
    let params: Vec<String> = (0..=k).map(|i| format!("p{i}")).collect();
    let args: Vec<String> =
        (0..k).map(|i| format!("(sel p{i} (\\z -> sel z p{}))", i + 1)).collect();
    let src = format!(
        "module Main exposing (..)\n\n\nsel : a -> a -> a\nsel x y =\n    x\n\n\nh q {} =\n    q {}\n",
        params.join(" "),
        args.join(" ")
    );
    // Run on a thread so that a regression fails after 30 s instead of hanging the suite.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let r = check(
            &project(src),
            &Options { retain: nuni_driver::Retain::TypedIr, ..Options::default() },
        );
        let _ = tx.send(r);
    });
    let result = rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("checking took over 30 s: type walks are not linear in shared nodes");
    let m = &result.modules[0];
    assert!(matches!(m.verdict, Verdict::Accept | Verdict::Limit), "{:?}", m.diagnostics);
    // Printing the exponential tree is bounded too.
    let t = m.typed.as_ref().unwrap();
    let ty =
        nuni_ir::display_type(&t.types, t.def_scheme[nuni_ir::DefIndex(1)].ty, &result.interner);
    assert!(ty.len() < 10_000_000, "printed {} bytes", ty.len());
}

#[test]
fn a_header_naming_another_module_is_a_syntax_error_at_the_name() {
    let src = "module Other exposing (..)\n\n\nx =\n    1\n".to_owned();
    let result = check(&project(src), &Options::default());
    let m = &result.modules[0];
    assert_eq!(m.verdict, Verdict::Reject(nuni_base::Phase::Syntax));
    let d = m
        .diagnostics
        .iter()
        .find(|d| d.code == nuni_base::codes::MODULE_NAME_MISMATCH)
        .expect("mismatch");
    // `Other` is bytes 7..12 of the file, in the module's own file.
    assert_eq!((d.primary.file, d.primary.start, d.primary.end), (m.file, 7, 12));
}

#[test]
fn a_source_directory_module_needs_a_header() {
    for src in ["", "x =\n    1\n", "-- a comment\nx =\n    1\n"] {
        let result = check(&project(src.to_owned()), &Options::default());
        let m = &result.modules[0];
        assert_eq!(m.verdict, Verdict::Reject(nuni_base::Phase::Syntax), "{src:?}");
        assert!(
            m.diagnostics.iter().any(|d| d.code == nuni_base::codes::MODULE_NAME_MISSING),
            "{src:?}: {:?}",
            m.diagnostics
        );
    }
}

#[test]
fn a_standalone_file_needs_no_header() {
    let mut p = project("x =\n    1\n".to_owned());
    p.packages[0].modules[0].in_source_dir = false;
    let result = check(&p, &Options::default());
    assert_eq!(result.modules[0].verdict, Verdict::Accept, "{:?}", result.modules[0].diagnostics);
}

/// What inference does not cover yet is a Types error (plan M3-D5), never a false accept.
#[test]
fn unsupported_constructs_are_types_errors() {
    for src in [
        // Grows smaller with every M4 checkpoint: operators and other modules' values wait for
        // imports (CP5). (An
        // `elm/core` module, so it may declare an infix operator.)
        "module Main exposing (..)\n\nimport Op exposing ((|+|))\n\n\nx =\n    1 |+| 2\n",
        "module Main exposing (..)\n\nimport Op\n\n\nx =\n    Op.plus\n",
    ] {
        let mut p = project(src.to_owned());
        p.packages[0].name = "elm/core".into();
        p.packages[0].modules.push(ModuleSource {
            name: "Op".into(),
            bytes: b"module Op exposing ((|+|), plus)\n\n\ninfix left 6 (|+|) = plus\n\n\nplus a b =\n    a\n"
                .to_vec(),
            in_source_dir: true,
        });
        let result = check(&p, &Options::default());
        let m = result.modules.iter().find(|m| m.name == "Main").expect("Main");
        assert_eq!(
            m.verdict,
            Verdict::Reject(nuni_base::Phase::Types),
            "{src:?}: {:?}",
            m.diagnostics
        );
        assert!(m.diagnostics.iter().any(|d| d.code == nuni_base::codes::UNSUPPORTED), "{src:?}");
    }
}

#[test]
fn aliases_used_twice_by_each_other_are_expanded_once() {
    // `type alias A_i = ( A_(i-1), A_(i-1) )`: a tree of 2^60 nodes as a DAG of 60. Expanding
    // each use anew would never finish; the interface records every alias's expansion.
    let mut src = String::from("module Main exposing (..)\n\n\ntype alias A0 =\n    ()\n");
    for i in 1..60 {
        src.push_str(&format!("\n\ntype alias A{i} =\n    ( A{p}, A{p} )\n", p = i - 1));
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let options = Options { through: nuni_base::Phase::Names, ..Options::default() };
        let _ = tx.send(check(&project(src), &options));
    });
    let result = rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("over 30 s: alias expansion is not linear in shared aliases");
    assert_eq!(result.modules[0].verdict, Verdict::Accept, "{:?}", result.modules[0].diagnostics);
}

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
    // regress: 83c4944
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

/// A project of one `elm/core`-named package (only core packages declare operators), with
/// `Ops` declaring `+` and `Main` using it.
fn with_plus(main: String) -> Project {
    let ops = "module Ops exposing (..)\n\n\ninfix left 6 (+) = add\n\n\nadd a b =\n    a\n";
    let mut p = project(main);
    p.packages[0].name = "elm/core".into();
    p.packages[0].modules.push(ModuleSource {
        name: "Ops".into(),
        bytes: ops.as_bytes().to_vec(),
        in_source_dir: true,
    });
    p
}

fn main_verdict(p: Project) -> (Verdict, Option<nuni_base::Diagnostic>) {
    let result = nuni_base::on_big_stack(move || check(&p, &Options::default()));
    let m = result.modules.into_iter().find(|m| m.name == "Main").expect("Main");
    (m.verdict, m.diagnostics.into_iter().next())
}

// regress: M4-CP8-R1-B1
#[test]
fn an_operator_chain_of_300_000_terms_is_accepted() {
    // A left-associated chain of n terms is n nested calls, walked iteratively (architecture,
    // "Spines"; CP8: 200,000 terms overflowed the stack).
    let mut main =
        String::from("module Main exposing (..)\n\nimport Ops exposing ((+))\n\n\nx =\n    1");
    for _ in 0..300_000 {
        // One term per line: Elm's columns are 16-bit (a 65,536-column line wraps).
        main.push_str("\n        + 1");
    }
    main.push('\n');
    let (v, d) = main_verdict(with_plus(main));
    assert_eq!(v, Verdict::Accept, "{d:?}");
}

// regress: M4-CP8-R1-B1
#[test]
fn an_operator_chain_inside_nested_lets_is_accepted() {
    // 200 `let`s nested through their definitions' bodies (within the CST nesting limit),
    // around a 19,750-term chain: each `let` adds frames between the chain's calls (CP8
    // review B1: a stack-hopping walk overflowed in debug builds).
    let mut src = vec![
        "module Main exposing (..)".to_owned(),
        String::new(),
        "import Ops exposing ((+))".into(),
        String::new(),
        String::new(),
        "x =".into(),
    ];
    let mut ind = 4;
    for i in 0..200 {
        src.push(format!("{}let", " ".repeat(ind)));
        src.push(format!("{}a{i} =", " ".repeat(ind + 4)));
        ind += 8;
    }
    src.push(format!("{}1", " ".repeat(ind)));
    for _ in 0..19_750 {
        src.push(format!("{}+ 1", " ".repeat(ind + 4)));
    }
    for i in (0..200).rev() {
        ind -= 8;
        src.push(format!("{}in", " ".repeat(ind)));
        src.push(format!("{}a{i}", " ".repeat(ind)));
    }
    let (v, d) = main_verdict(with_plus(src.join("\n") + "\n"));
    assert_eq!(v, Verdict::Accept, "{d:?}");
}

// regress: M4-CP8-R1-B2
#[test]
fn an_arrow_chain_past_the_type_depth_is_a_limit() {
    // `f : U -> U -> … -> U` is a spine too (CP8 review B2: 300,000 arrows overflowed the
    // stack, 20,000 were cut silently): walked iteratively, deeper than 10,000 a `Limit`.
    let chain = |n: usize| {
        let mut src =
            String::from("module Main exposing (..)\n\n\ntype U\n    = U\n\n\nf :\n    U");
        for _ in 0..n {
            src.push_str("\n    -> U");
        }
        src.push_str("\nf x =\n    f x\n");
        project(src)
    };
    for n in [20_000, 300_000] {
        let (v, d) = main_verdict(chain(n));
        assert_eq!(v, Verdict::Limit, "{n}: {d:?}");
        assert_eq!(d.map(|d| d.code), Some(nuni_base::codes::TYPE_DEPTH_LIMIT), "{n}");
    }
    let (v, d) = main_verdict(chain(5_000));
    assert_eq!(v, Verdict::Accept, "{d:?}");
}

// regress: M4-CP8-R1-B2
#[test]
fn a_cons_pattern_chain_of_300_000_is_checked() {
    // `a0 :: a1 :: … :: rest` is a spine (architecture, "Spines").
    let mut src = String::from("module Main exposing (..)\n\n\nf l =\n    case l of\n        a0");
    for i in 1..300_000 {
        src.push_str(&format!("\n            :: a{i}"));
    }
    src.push_str("\n            :: rest ->\n            rest\n\n        _ ->\n            l\n");
    let (v, d) = main_verdict(project(src));
    assert_eq!(v, Verdict::Accept, "{d:?}");
}

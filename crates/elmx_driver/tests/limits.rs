//! I5 through the whole pipeline: deep types built without deep syntax end in `Limit`, never
//! a crash.

use elmx_base::{DiagCode, DiagKind, Phase, codes};
use elmx_driver::{
    ModuleOutcome, ModuleSource, Options, Package, Project, ProjectResult, Retain, Verdict, check,
};
use elmx_ir::TypeView;

/// One application package of these modules.
fn project(modules: Vec<(&str, String)>) -> Project {
    let modules = modules
        .into_iter()
        .map(|(name, src)| ModuleSource {
            name: name.into(),
            bytes: src.into_bytes(),
            in_source_dir: true,
        })
        .collect();
    Project {
        packages: vec![Package { name: "app".into(), modules, ..Package::default() }],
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
    let result = check(&project(vec![("Main", src)]), &Options::default());
    let m = &result.modules[0];
    assert_eq!(m.verdict, Verdict::Limit, "{:?}", m.diagnostics.first());
}

#[test]
fn short_chains_are_accepted() {
    let mut src = String::from("module Main exposing (..)\n\n\nx0 =\n    1\n");
    for n in 1..100 {
        src.push_str(&format!("\n\nx{n} =\n    \\_ -> x{}\n", n - 1));
    }
    let result = check(&project(vec![("Main", src)]), &Options::default());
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
            &project(vec![("Main", src)]),
            &Options { retain: elmx_driver::Retain::TypedIr, ..Options::default() },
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
        elmx_ir::display_type(&t.types, t.def_scheme[elmx_ir::DefIndex(1)].ty, &result.interner);
    assert!(ty.len() < 10_000_000, "printed {} bytes", ty.len());
}

#[test]
fn a_header_naming_another_module_is_a_syntax_error_at_the_name() {
    let src = "module Other exposing (..)\n\n\nx =\n    1\n".to_owned();
    let result = check(&project(vec![("Main", src)]), &Options::default());
    let m = &result.modules[0];
    assert_eq!(m.verdict, Verdict::Reject(elmx_base::Phase::Syntax));
    let d = m
        .diagnostics
        .iter()
        .find(|d| d.code == elmx_base::codes::MODULE_NAME_MISMATCH)
        .expect("mismatch");
    // `Other` is bytes 7..12 of the file, in the module's own file.
    assert_eq!((d.primary.file, d.primary.start, d.primary.end), (m.file, 7, 12));
}

#[test]
fn a_source_directory_module_needs_a_header() {
    for src in ["", "x =\n    1\n", "-- a comment\nx =\n    1\n"] {
        let result = check(&project(vec![("Main", src.to_owned())]), &Options::default());
        let m = &result.modules[0];
        assert_eq!(m.verdict, Verdict::Reject(elmx_base::Phase::Syntax), "{src:?}");
        assert!(
            m.diagnostics.iter().any(|d| d.code == elmx_base::codes::MODULE_NAME_MISSING),
            "{src:?}: {:?}",
            m.diagnostics
        );
    }
}

#[test]
fn a_standalone_file_needs_no_header() {
    let mut p = project(vec![("Main", "x =\n    1\n".to_owned())]);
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
        let options = Options { through: elmx_base::Phase::Names, ..Options::default() };
        let _ = tx.send(check(&project(vec![("Main", src)]), &options));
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
    let mut p = project(vec![("Main", main)]);
    p.packages[0].name = "elm/core".into();
    p.packages[0].modules.push(ModuleSource {
        name: "Ops".into(),
        bytes: ops.as_bytes().to_vec(),
        in_source_dir: true,
    });
    p
}

fn main_verdict(p: Project) -> (Verdict, Option<elmx_base::Diagnostic>) {
    let result = elmx_base::on_big_stack(move || check(&p, &Options::default()));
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
        project(vec![("Main", src)])
    };
    for n in [20_000, 300_000] {
        let (v, d) = main_verdict(chain(n));
        assert_eq!(v, Verdict::Limit, "{n}: {d:?}");
        assert_eq!(d.map(|d| d.code), Some(elmx_base::codes::TYPE_DEPTH_LIMIT), "{n}");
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
    let (v, d) = main_verdict(project(vec![("Main", src)]));
    assert_eq!(v, Verdict::Accept, "{d:?}");
}

// The type builder's cuts (plan E3, CP4): the depth of the type it builds, aliases counted,
// cut at `MAX_TYPE_DEPTH` (a node 10,000 or more from the root) with one `Limit` per builder.

const LIB_HEAD: &str = "module Lib exposing (..)\n\n\ntype U\n    = U\n";

/// `type alias {name} = U -> U -> … -> U` with `arrows` arrows.
fn arrow_alias(name: &str, arrows: usize) -> String {
    let mut s = format!("\n\ntype alias {name} =\n    U");
    for _ in 0..arrows {
        s.push_str("\n    -> U");
    }
    s.push('\n');
    s
}

/// One application package of these modules, checked with the typed IR kept.
fn check_modules(modules: Vec<(&str, String)>) -> ProjectResult {
    let p = project(modules);
    let options = Options { retain: Retain::TypedIr, ..Options::default() };
    elmx_base::on_big_stack(move || check(&p, &options))
}

fn outcome<'r>(r: &'r ProjectResult, name: &str) -> &'r ModuleOutcome {
    r.modules.iter().find(|m| m.name == name).expect("the module")
}

/// The (phase, code) of each `Limit` of a module.
fn limits(m: &ModuleOutcome) -> Vec<(Phase, DiagCode)> {
    m.diagnostics.iter().filter(|d| d.kind == DiagKind::Limit).map(|d| (d.phase, d.code)).collect()
}

/// Whether the type of `Main`'s top-level `def` holds the poison type anywhere.
fn has_error_type(r: &ProjectResult, def: &str) -> bool {
    let typed = outcome(r, "Main").typed.as_ref().expect("Main was analyzed");
    let (i, _) = typed
        .hir
        .defs
        .iter_enumerated()
        .find(|(_, d)| r.interner.resolve(d.name) == def)
        .expect("the definition");
    let t = &typed.types;
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![typed.def_scheme[i].ty];
    while let Some(x) = stack.pop() {
        if !seen.insert(x) {
            continue;
        }
        match t.view(x) {
            TypeView::Error => return true,
            TypeView::App(_, xs) | TypeView::Tuple(xs) => stack.extend(xs),
            TypeView::Fn(a, b) => stack.extend([a, b]),
            TypeView::Record { fields, ext, .. } => {
                stack.extend(fields.iter().map(|&(_, f)| f).chain(ext));
            }
            TypeView::Alias { args, actual, .. } => {
                stack.extend(args.iter().copied().chain([actual]))
            }
            TypeView::Var { .. } | TypeView::Unit => {}
        }
    }
    false
}

#[test]
fn the_deepest_alias_a_module_accepts_imports_whole() {
    // `A` is 9,999 arrows: its deepest node is 9,999 from its root, the deepest accepted.
    // `f : A` has no parameters, so `A` is the root of its type, imported whole.
    let lib = format!("{LIB_HEAD}{}", arrow_alias("A", 9_999));
    let main = "module Main exposing (..)\n\nimport Lib exposing (A)\n\n\nf : A\nf =\n    g\n\n\ng x =\n    g x\n";
    let r = check_modules(vec![("Lib", lib), ("Main", main.into())]);
    assert_eq!(outcome(&r, "Lib").verdict, Verdict::Accept, "{:?}", outcome(&r, "Lib").diagnostics);
    assert_eq!(
        outcome(&r, "Main").verdict,
        Verdict::Accept,
        "{:?}",
        outcome(&r, "Main").diagnostics
    );
    assert!(!has_error_type(&r, "f"), "`f`'s type was cut");
}

#[test]
fn an_annotation_that_needs_its_alias_expanded_counts_the_alias() {
    // With a parameter, canonicalization expands `A` to count its arrows: the alias node
    // and its 9,999 arrows are 10,000 deep, so its builder cuts (by design: the alias counts).
    let lib = format!("{LIB_HEAD}{}", arrow_alias("A", 9_999));
    let main = "module Main exposing (..)\n\nimport Lib exposing (A)\n\n\nf : A\nf x =\n    f x\n";
    let r = check_modules(vec![("Lib", lib), ("Main", main.into())]);
    let m = outcome(&r, "Main");
    assert_eq!(m.verdict, Verdict::Limit, "{:?}", m.diagnostics);
    assert_eq!(limits(m), [(Phase::Names, codes::TYPE_DEPTH_LIMIT)], "{:?}", m.diagnostics);
}

#[test]
fn an_alias_chain_declared_top_down_is_cut_at_the_depth() {
    // `A_i = U -> A_(i+1)`: building `A0` first expands every later alias inside it, two
    // levels each, so its type passes 10,000 deep however the memo is used.
    let mut src = String::from("module Main exposing (..)\n\n\ntype U\n    = U\n");
    let n = 6_000;
    for i in 0..n {
        src.push_str(&format!("\n\ntype alias A{i} =\n    U -> A{}\n", i + 1));
    }
    src.push_str(&format!("\n\ntype alias A{n} =\n    U\n"));
    let r = check_modules(vec![("Main", src)]);
    let m = outcome(&r, "Main");
    assert_eq!(m.verdict, Verdict::Limit, "{:?}", m.diagnostics.first());
    assert_eq!(limits(m), [(Phase::Types, codes::TYPE_DEPTH_LIMIT)]);
}

#[test]
fn a_rename_chain_of_100_000_aliases_is_one_limit() {
    // `A_i = A_(i+1)`, declared top-down: the recursion is cut on the way down, so the
    // stack never holds more than the depth's frames.
    let mut src = String::from("module Main exposing (..)\n\n\ntype U\n    = U\n");
    let n = 100_000;
    for i in 0..n {
        src.push_str(&format!("\n\ntype alias A{i} =\n    A{}\n", i + 1));
    }
    src.push_str(&format!("\n\ntype alias A{n} =\n    U\n"));
    let r = check_modules(vec![("Main", src)]);
    let m = outcome(&r, "Main");
    assert_eq!(m.verdict, Verdict::Limit, "{:?}", m.diagnostics.first());
    assert_eq!(limits(m), [(Phase::Types, codes::TYPE_DEPTH_LIMIT)]);
}

#[test]
fn an_imported_alias_copied_past_the_depth_is_cut() {
    // `C` puts `Lib`'s 6,000-arrow `B` under 5,000 arrows of its own: the copy of `B`'s body
    // passes 10,000 deep.
    let lib = format!("{LIB_HEAD}{}", arrow_alias("B", 6_000));
    let mut main = String::from(
        "module Main exposing (..)\n\nimport Lib exposing (B, U)\n\n\ntype alias C =\n    U",
    );
    for _ in 0..5_000 {
        main.push_str("\n    -> U");
    }
    main.push_str("\n    -> B\n");
    let r = check_modules(vec![("Lib", lib), ("Main", main)]);
    assert_eq!(outcome(&r, "Lib").verdict, Verdict::Accept);
    let m = outcome(&r, "Main");
    assert_eq!(m.verdict, Verdict::Limit, "{:?}", m.diagnostics.first());
    assert_eq!(limits(m), [(Phase::Types, codes::TYPE_DEPTH_LIMIT)]);
}

/// `Main` declaring `U`, then `decls`, checked alone: its `Limit`s.
fn main_limits(decls: &str) -> Vec<(Phase, DiagCode)> {
    let src = format!("module Main exposing (..)\n\n\ntype U\n    = U\n{decls}");
    let r = check_modules(vec![("Main", src)]);
    limits(outcome(&r, "Main"))
}

/// `U -> U -> … -> {last}` with `arrows` arrows, on one line.
fn arrows_to(arrows: usize, last: &str) -> String {
    format!("{}{last}", "U -> ".repeat(arrows))
}

#[test]
fn an_argument_substituted_deep_into_an_alias_is_measured_there() {
    // `Deep a` puts `a` 5,001 below its root; the 5,000-arrow argument, built 1 below, lands
    // there: 10,001 deep. Only the depth of what substitution brings in shows it.
    let decls = format!(
        "\n\ntype alias Deep a =\n    {}\n\n\ntype alias X =\n    Deep ({})\n",
        arrows_to(5_000, "a"),
        arrows_to(5_000, "U")
    );
    assert_eq!(main_limits(&decls), [(Phase::Types, codes::TYPE_DEPTH_LIMIT)]);
}

#[test]
fn an_expansion_reused_deeper_is_measured_there() {
    // `B` (6,000 arrows) is expanded first near the root, then reused from the memo under
    // 5,000 arrows: 11,002 deep there.
    let decls = format!(
        "\n\ntype alias B =\n    {}\n\n\ntype alias C =\n    ( B, {} )\n",
        arrows_to(6_000, "U"),
        arrows_to(5_000, "B")
    );
    assert_eq!(main_limits(&decls), [(Phase::Types, codes::TYPE_DEPTH_LIMIT)]);
}

#[test]
fn an_argument_substituted_deep_into_an_imported_alias_is_measured_there() {
    // As above, with `Deep` in `Lib`: the argument lands 5,001 below `Deep`'s root as its body
    // is copied.
    let lib = format!("{LIB_HEAD}\n\ntype alias Deep a =\n    {}\n", arrows_to(5_000, "a"));
    let main = format!(
        "module Main exposing (..)\n\nimport Lib exposing (Deep, U)\n\n\ntype alias X =\n    Deep ({})\n",
        arrows_to(5_000, "U")
    );
    let r = check_modules(vec![("Lib", lib), ("Main", main)]);
    assert_eq!(outcome(&r, "Lib").verdict, Verdict::Accept);
    assert_eq!(limits(outcome(&r, "Main")), [(Phase::Types, codes::TYPE_DEPTH_LIMIT)]);
}

#[test]
fn a_node_an_imported_alias_shares_is_measured_where_it_is_reused() {
    // `Lib`'s `D` holds `List (6,000 arrows)` twice, one node: near the root, and under 3,000
    // arrows (9,002 deep, accepted). `Main` puts `D` under 1,000 arrows: the copy reuses the
    // shared node 4,002 below the root, 10,003 deep.
    let chain = format!("List ({})", arrows_to(6_000, "U"));
    let lib =
        format!("{LIB_HEAD}\n\ntype alias D =\n    ( {chain}, {} )\n", arrows_to(3_000, &chain));
    let main = format!(
        "module Main exposing (..)\n\nimport Lib exposing (D, U)\n\n\ntype alias X =\n    {}\n",
        arrows_to(1_000, "D")
    );
    let r = check_modules(vec![("Lib", lib), ("Main", main)]);
    assert_eq!(outcome(&r, "Lib").verdict, Verdict::Accept, "{:?}", outcome(&r, "Lib").diagnostics);
    assert_eq!(limits(outcome(&r, "Main")), [(Phase::Types, codes::TYPE_DEPTH_LIMIT)]);
}

#[test]
fn an_alias_1_001_arrows_deep_is_accepted() {
    // Cut silently before E3 (the builder counted recursion past 1,000).
    let lib = format!("{LIB_HEAD}{}", arrow_alias("A", 1_001));
    let main =
        "module Main exposing (..)\n\nimport Lib exposing (A)\n\n\nf : A -> ()\nf _ =\n    ()\n";
    let r = check_modules(vec![("Lib", lib), ("Main", main.into())]);
    assert_eq!(
        outcome(&r, "Main").verdict,
        Verdict::Accept,
        "{:?}",
        outcome(&r, "Main").diagnostics
    );
    assert!(!has_error_type(&r, "f"), "`f`'s type was cut");
}

#[test]
fn a_port_whose_type_is_cut_is_a_limit_not_a_bad_port() {
    // `out : A -> Cmd msg` with `A` 9,999 arrows: canonicalization's port builder counts the
    // alias, so `A`'s arrows end 10,001 deep, and the builder cuts. (Inference converts an
    // imported alias from depth 0 wherever it sits, so it does not cut here: logged for E6.)
    let lib = format!("{LIB_HEAD}{}", arrow_alias("A", 9_999));
    let cmd = "module Platform.Cmd exposing (..)\n\n\ntype Cmd msg\n    = Cmd\n";
    let main = "port module Main exposing (..)\n\nimport Lib exposing (A)\nimport Platform.Cmd exposing (Cmd)\n\n\nport out : A -> Cmd msg\n";
    let r = check_modules(vec![("Lib", lib), ("Platform.Cmd", cmd.into()), ("Main", main.into())]);
    let m = outcome(&r, "Main");
    assert_eq!(m.verdict, Verdict::Limit, "{:?}", m.diagnostics);
    assert_eq!(limits(m), [(Phase::Names, codes::TYPE_DEPTH_LIMIT)], "{:?}", m.diagnostics);
    assert!(m.diagnostics.iter().all(|d| d.code != codes::BAD_PORT), "{:?}", m.diagnostics);
}

// Inference's own depth cuts (plan E6, E6-D3): each reports one `Limit` at the nearest place
// holding a span and yields the poison type, never an answer that becomes another diagnostic.
// Each test asserts the place, so the freeze and builder backstops (at the module's start, at
// an alias) cannot stand in for a removed report.

/// `Main`'s head: the unions `U` and `V`, and `same`, whose two arguments unify.
const MAIN_HEAD: &str = "module Main exposing (..)\n\n\ntype U\n    = U\n\n\ntype V\n    = V\n\n\nsame : a -> a -> ()\nsame p q =\n    ()\n";

/// `List (U -> … -> {last})` with 9,998 arrows: its deepest nodes are 9,999 below its root,
/// the deepest every walk accepts, so one level above it is a cut.
fn deepest(last: &str) -> String {
    format!("List ({})", arrows_to(9_998, last))
}

/// `x`, a polymorphic value of type [`deepest`]`("a")`, and `g`, a ground one ending in `U`.
fn deep_values() -> String {
    format!("\n\nx : {}\nx =\n    []\n\n\ng : {}\ng =\n    []\n", deepest("a"), deepest("U"))
}

/// The byte range of `needle`'s last occurrence in `src`.
fn last_span(src: &str, needle: &str) -> std::ops::Range<usize> {
    let s = src.rfind(needle).expect(needle);
    s..s + needle.len()
}

/// `Main`'s Types diagnostics.
fn types_diags(m: &ModuleOutcome) -> Vec<&elmx_base::Diagnostic> {
    m.diagnostics.iter().filter(|d| d.phase == Phase::Types).collect()
}

/// Asserts that `Main`'s only Types diagnostic is the depth `Limit`, at `at` (bytes of its
/// source), saying `message`.
#[track_caller]
fn assert_only_depth_limit(r: &ProjectResult, at: std::ops::Range<usize>, message: &str) {
    let m = outcome(r, "Main");
    let d = types_diags(m);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!((d[0].kind, d[0].code), (DiagKind::Limit, codes::TYPE_DEPTH_LIMIT), "{d:?}");
    let place = (d[0].primary.file, d[0].primary.start as usize, d[0].primary.end as usize);
    assert_eq!(place, (m.file, at.start, at.end), "{d:?}");
    assert_eq!(d[0].message, message);
}

#[test]
fn a_rename_chain_of_local_aliases_is_cut_at_the_annotation() {
    // regress: E6 (review-log "For E6"): `A_i = A_(i-1)` expanded with no depth recursed once
    // per alias (100,000 frames); before E6 the only `Limit` was the interface builder's, at
    // an alias.
    let n = 100_000;
    let mut src = format!("{MAIN_HEAD}\n\ntype alias A0 =\n    U\n");
    for i in 1..=n {
        src.push_str(&format!("\n\ntype alias A{i} =\n    A{}\n", i - 1));
    }
    let ann = format!("A{n}");
    src.push_str(&format!("\n\nf : {ann}\nf =\n    U\n"));
    let r = check_modules(vec![("Main", src.clone())]);
    assert_only_depth_limit(&r, last_span(&src, &ann), elmx_base::TYPE_DEPTH_MESSAGE);
}

#[test]
fn a_chain_alternating_local_and_imported_aliases_is_cut_at_the_annotation() {
    // `A_i = Lib.Id A_(i+1)`: an imported alias's arguments are converted one level down, so
    // the depth runs through it (plan E6-D7; it restarted at 0 there).
    let lib = "module Lib exposing (..)\n\n\ntype alias Id a =\n    a\n";
    let n = 100_000;
    let mut src = MAIN_HEAD.replace("\n\n\ntype U", "\n\nimport Lib\n\n\ntype U");
    for i in 0..n {
        src.push_str(&format!("\n\ntype alias A{i} =\n    Lib.Id A{}\n", i + 1));
    }
    src.push_str(&format!("\n\ntype alias A{n} =\n    U\n\n\nf : A0\nf =\n    U\n"));
    let r = check_modules(vec![("Lib", lib.into()), ("Main", src.clone())]);
    assert_eq!(outcome(&r, "Lib").verdict, Verdict::Accept);
    assert_only_depth_limit(&r, last_span(&src, "A0"), elmx_base::TYPE_DEPTH_MESSAGE);
}

#[test]
fn the_deepest_local_alias_a_module_accepts_is_expanded_whole() {
    // The local twin of `the_deepest_alias_a_module_accepts_imports_whole`: the alias counts
    // one level and its arrows are one spine, so 9,999 arrows stay accepted, uncut.
    let src = format!(
        "{MAIN_HEAD}{}\n\nf : A\nf =\n    h\n\n\nh y =\n    h y\n",
        arrow_alias("A", 9_999)
    );
    let r = check_modules(vec![("Main", src)]);
    let m = outcome(&r, "Main");
    assert_eq!(m.verdict, Verdict::Accept, "{:?}", m.diagnostics);
    assert!(!has_error_type(&r, "f"), "`f`'s type was cut");
}

#[test]
fn an_arrow_spine_too_long_inside_an_alias_is_cut_at_the_annotation() {
    // The spine's cut reports at the annotation being converted, never inside the alias.
    let src = format!(
        "{MAIN_HEAD}{}\n\nf : A\nf =\n    h\n\n\nh y =\n    h y\n",
        arrow_alias("A", 10_000)
    );
    let r = check_modules(vec![("Main", src.clone())]);
    assert_only_depth_limit(
        &r,
        last_span(&src, "f : A").start + 4..last_span(&src, "f : A").end,
        elmx_base::TYPE_DEPTH_MESSAGE,
    );
}

#[test]
fn a_constructor_over_a_rename_chain_is_cut_at_its_use() {
    // A union's argument converted at a use of its constructor: the use is the place.
    let n = 20_000;
    let mut src = format!("{MAIN_HEAD}\n\ntype alias A0 =\n    U\n");
    for i in 1..=n {
        src.push_str(&format!("\n\ntype alias A{i} =\n    A{}\n", i - 1));
    }
    src.push_str(&format!("\n\ntype T\n    = T A{n}\n\n\nt =\n    T U\n"));
    let r = check_modules(vec![("Main", src.clone())]);
    assert_only_depth_limit(
        &r,
        last_span(&src, "T U").start..last_span(&src, "T U").start + 1,
        elmx_base::TYPE_DEPTH_MESSAGE,
    );
}

#[test]
fn a_binding_past_the_depth_is_cut_at_the_value() {
    // The occurs check walks the tuple a list's element is bound to: 10,000 deep.
    let src = format!("{MAIN_HEAD}{}\n\ny =\n    [ ( x, U ) ]\n", deep_values());
    let r = check_modules(vec![("Main", src.clone())]);
    assert_only_depth_limit(&r, last_span(&src, "( x, U )"), elmx_base::TYPE_DEPTH_MESSAGE);
}

#[test]
fn a_unification_past_the_depth_is_cut_at_the_argument() {
    // `x`'s copy against the ground `g`, one level down: their leaves meet 10,000 deep.
    let src = format!("{MAIN_HEAD}{}\n\nz =\n    same ( g, U ) ( x, U )\n", deep_values());
    let r = check_modules(vec![("Main", src.clone())]);
    assert_only_depth_limit(&r, last_span(&src, "( x, U )"), elmx_base::TYPE_DEPTH_MESSAGE);
}

// regress: E6-CP2 (848f672)
#[test]
fn a_failed_link_poisoned_past_the_depth_is_a_limit_not_a_mismatch() {
    // `( q, V )` against `( x, U )`: `q` takes `x`'s copy, then `V` and `U` fail. The walk that
    // poisons the cycles the link may have closed passes `q`, 10,000 deep: it cannot finish,
    // so the failure is the `Limit` (it was a TYPE MISMATCH, with the walk cut silently).
    let src = format!("{MAIN_HEAD}{}\n\nz q =\n    same ( q, V ) ( x, U )\n", deep_values());
    let r = check_modules(vec![("Main", src.clone())]);
    let m = outcome(&r, "Main");
    let limits: Vec<_> = types_diags(m).into_iter().filter(|d| d.kind == DiagKind::Limit).collect();
    assert_eq!(limits.len(), 1, "{:?}", m.diagnostics);
    let at = last_span(&src, "( x, U )");
    let place = (limits[0].primary.start as usize, limits[0].primary.end as usize);
    assert_eq!(place, (at.start, at.end), "{limits:?}");
    assert_eq!(
        (limits[0].code, limits[0].message.as_str()),
        (codes::TYPE_DEPTH_LIMIT, elmx_base::TYPE_DEPTH_MESSAGE)
    );
    assert!(m.diagnostics.iter().all(|d| d.code != codes::TYPE_MISMATCH), "{:?}", m.diagnostics);
}

/// `{x}0 = U` and `{x}k = [ {x}(k-1) ]` up to `n`: ground types, each `List` over the last.
fn list_chain(x: &str, n: usize) -> String {
    let mut s = format!("\n\n{x}0 =\n    U\n");
    for k in 1..=n {
        s.push_str(&format!("\n\n{x}{k} =\n    [ {x}{} ]\n", k - 1));
    }
    s
}

// regress: E6-CP2 (848f672)
#[test]
fn two_ground_types_compared_past_the_depth_are_a_limit_not_a_mismatch() {
    // Two chains built apart are equal, but their comparison reaches 10,000 deep: the
    // `Limit`, not a TYPE MISMATCH (the cut answered "unequal" and kept it).
    let n = 10_001;
    let src = format!(
        "{MAIN_HEAD}{}{}\n\nz =\n    same x{n} y{n}\n",
        list_chain("x", n),
        list_chain("y", n)
    );
    let r = check_modules(vec![("Main", src.clone())]);
    assert_only_depth_limit(&r, last_span(&src, &format!("y{n}")), elmx_base::TYPE_DEPTH_MESSAGE);
}

// regress: E6-CP2 (848f672)
#[test]
fn a_recorded_type_past_the_depth_is_cut_where_it_is_frozen() {
    // `p ()` against `r ()`: `c` takes `U -> … -> e` and `e` takes `U -> … -> d`, each binding
    // 5,000 deep, but `p ()`'s type is now 10,001 deep, and only freezing walks it: reported
    // at the module's start (it panicked in debug builds: "a recorded type cut with no Types
    // diagnostic").
    let src = format!(
        "{MAIN_HEAD}\n\np : () -> ( c, {} )\np u =\n    p u\n\n\nr : () -> ( {}, e )\nr u =\n    r u\n\n\nz =\n    same (p ()) (r ())\n",
        arrows_to(5_000, "d"),
        arrows_to(5_000, "e")
    );
    let r = check_modules(vec![("Main", src)]);
    assert_only_depth_limit(&r, 0..0, "a recorded type is nested more than 10,000 levels deep");
}

#[test]
fn an_annotation_generalized_past_the_depth_is_cut_at_its_name() {
    // `a` sits 10,000 below the root: generalizing stops above it (it had left `a` out of the
    // quantifiers silently; freezing then reported at the module's start).
    let src = format!("{MAIN_HEAD}\n\nf : List ({})\nf =\n    []\n", arrows_to(9_999, "a"));
    let r = check_modules(vec![("Main", src.clone())]);
    assert_only_depth_limit(
        &r,
        last_span(&src, "\nf =").start + 1..last_span(&src, "\nf =").start + 2,
        elmx_base::TYPE_DEPTH_MESSAGE,
    );
    // `f`'s type is the poison type, not the part above the cut. (The quantifier walk after it
    // meets the same cut at the same name, so the place alone cannot tell the two apart.)
    let typed = outcome(&r, "Main").typed.as_ref().expect("Main was analyzed");
    let (f, _) = typed
        .hir
        .defs
        .iter_enumerated()
        .find(|(_, d)| r.interner.resolve(d.name) == "f")
        .expect("f");
    assert!(matches!(typed.types.view(typed.def_scheme[f].ty), TypeView::Error));
}

#[test]
fn an_imported_type_converted_past_the_depth_is_cut_at_its_use() {
    // `Lib.v`'s type reuses `X` (9,000 arrows) under 5,000 arrows: frozen as a shared node,
    // so `Lib` is accepted, but its conversion in `Main` passes 10,000 deep (it was poisoned
    // silently there, and freezing reported at the module's start).
    let lib = format!(
        "{LIB_HEAD}\n\ntype alias X =\n    {}\n\n\nx : X\nx p =\n    x p\n\n\ny : {}\ny p =\n    y p\n\n\nv : ( {}, X )\nv =\n    ( y, x )\n",
        arrows_to(9_000, "U"),
        arrows_to(5_000, "X"),
        arrows_to(5_000, "X")
    );
    let src = format!("{MAIN_HEAD}\n\nw =\n    Lib.v\n")
        .replace("\n\n\ntype U", "\n\nimport Lib\n\n\ntype U");
    let r = check_modules(vec![("Lib", lib), ("Main", src.clone())]);
    assert_eq!(outcome(&r, "Lib").verdict, Verdict::Accept, "{:?}", outcome(&r, "Lib").diagnostics);
    assert_only_depth_limit(&r, last_span(&src, "Lib.v"), elmx_base::TYPE_DEPTH_MESSAGE);
}

#[test]
fn a_mismatch_outranks_a_cut_among_shared_fields() {
    // Field `a` is cut, field `b` fails: the module gets the TYPE MISMATCH (a real error),
    // not the `Limit` the first failing field gave.
    let src = format!(
        "{MAIN_HEAD}{}\n\nz =\n    same {{ a = g, b = V }} {{ a = x, b = U }}\n",
        deep_values()
    );
    let r = check_modules(vec![("Main", src)]);
    let m = outcome(&r, "Main");
    let codes: Vec<_> = types_diags(m).iter().map(|d| (d.kind, d.code)).collect();
    assert_eq!(codes, [(DiagKind::Error, codes::TYPE_MISMATCH)], "{:?}", m.diagnostics);
}

#[test]
fn a_mismatch_message_cuts_its_types_silently() {
    // Freezing `( x, U )` for the message stops 10,000 deep, as printing stops at 60 nodes: a
    // message's own bound, not the module's types, so no `Limit` (plan E6-D3).
    let src = format!("{MAIN_HEAD}{}\n\nz =\n    same V ( x, U )\n", deep_values());
    let r = check_modules(vec![("Main", src)]);
    let m = outcome(&r, "Main");
    let codes: Vec<_> = m.diagnostics.iter().map(|d| (d.kind, d.code)).collect();
    assert_eq!(codes, [(DiagKind::Error, codes::TYPE_MISMATCH)], "{:?}", m.diagnostics);
}

/// An effect module `Fx` (`command = MyCmd`) with `cmdMap` annotated `map`, checked with the
/// core modules it imports: its outcome and source.
fn effect_module(map: &str) -> (ModuleOutcome, String) {
    let fx = format!(
        "effect module Fx where {{ command = MyCmd }} exposing (..)\n\nimport Elm.Kernel.Fx\nimport Platform\nimport Basics exposing (Never)\nimport Platform.Cmd exposing (Cmd)\n\n\ntype U\n    = U\n\n\ntype MyCmd msg\n    = Send msg\n\n\ntype alias State =\n    ()\n\n\ninit : Platform.Task Never State\ninit =\n    Elm.Kernel.Fx.init\n\n\nonEffects : Platform.Router msg Never -> List (MyCmd msg) -> State -> Platform.Task Never State\nonEffects router cmds state =\n    Elm.Kernel.Fx.onEffects\n\n\nonSelfMsg : Platform.Router msg Never -> Never -> State -> Platform.Task Never State\nonSelfMsg router self state =\n    Elm.Kernel.Fx.onSelfMsg\n\n\n{map}\ncmdMap f c =\n    cmdMap f c\n"
    );
    let core = "module Platform exposing (..)\n\n\ntype Task x a\n    = Task\n\n\ntype Router a b\n    = Router\n";
    let basics = "module Basics exposing (..)\n\n\ntype Never\n    = Never Never\n";
    let cmd = "module Platform.Cmd exposing (..)\n\n\ntype Cmd msg\n    = Cmd\n";
    let modules = [("Platform", core), ("Basics", basics), ("Platform.Cmd", cmd), ("Fx", &fx)]
        .iter()
        .map(|(n, b)| ModuleSource {
            name: (*n).into(),
            bytes: b.as_bytes().to_vec(),
            in_source_dir: true,
        })
        .collect();
    let p = Project {
        packages: vec![Package {
            name: "elm/core".into(),
            modules,
            kernel_modules: vec!["Elm.Kernel.Fx".into()],
            ..Package::default()
        }],
        root: 0,
    };
    let r = elmx_base::on_big_stack(move || check(&p, &Options::default()));
    let m = r.modules.into_iter().find(|m| m.name == "Fx").expect("Fx");
    (m, fx)
}

#[test]
fn an_effect_map_checked_past_the_depth_is_cut_at_its_name() {
    // `a` meets `( c, U -> … -> x )` and `( U -> … -> y, y )`: `c` takes the second's spine,
    // `y` the first's, so `a` is 10,001 deep, and the walk asking whether it stays generic
    // stops before any variable (it answered "generic" silently).
    let map = format!(
        "cmdMap : (( c, {} ) -> b) -> MyCmd ( {}, y ) -> MyCmd b",
        arrows_to(5_000, "x"),
        arrows_to(5_000, "y")
    );
    let (m, src) = effect_module(&map);
    let d = types_diags(&m);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!((d[0].kind, d[0].code), (DiagKind::Limit, codes::TYPE_DEPTH_LIMIT), "{d:?}");
    let at = last_span(&src, "\ncmdMap f c").start + 1;
    assert_eq!((d[0].primary.start as usize, d[0].primary.end as usize), (at, at + 6), "{d:?}");
    assert_eq!(d[0].message, elmx_base::TYPE_DEPTH_MESSAGE);
}

#[test]
fn the_parser_nesting_limit_comes_before_the_type_depth() {
    // The limits nest (architecture E7): parentheses past the parser's 512 levels stop a type
    // annotation in the parser, long before the type depth (10,000) could; the type builder
    // and inference share the latter, and recheck has none.
    const { assert!(elmx_syntax::MAX_DEPTH < elmx_base::MAX_TYPE_DEPTH) };
    let n = elmx_syntax::MAX_DEPTH as usize + 1;
    let src = format!(
        "module Main exposing (..)\n\n\ntype U\n    = U\n\n\nu : {}U{}\nu =\n    U\n",
        "(".repeat(n),
        ")".repeat(n)
    );
    let r = check_modules(vec![("Main", src)]);
    let m = outcome(&r, "Main");
    assert_eq!(m.verdict, Verdict::Limit);
    let diagnostics: Vec<_> = m.diagnostics.iter().map(|d| (d.kind, d.phase, d.code)).collect();
    assert_eq!(diagnostics, [(DiagKind::Limit, Phase::Syntax, codes::NESTING_LIMIT)]);
}

//! The backend on real programs: every `tests/run/` program through the differential, the
//! stages' invariants on the bank's generated programs, a trusted
//! dependency's flaws (a non-total `case` traps, an ill-typed expression is a
//! `Backend` diagnostic), the limits of each stage, and the runtime's traps.

use std::path::{Path, PathBuf};
use std::time::Duration;

use nuni::toolchain::{self, Profile};
use nuni_base::{DiagKind, Diagnostic, Phase, codes};
use nuni_core::{Expr, Limits, Outcome, Trap};
use nuni_driver::{Build, ModuleSource, Package, Project, ProjectResult, Roots};
use nuni_ir::DefIndex;
use nuni_low::{Atom, BlockId, End, Func, Low, Op, Stmt, VarId};
use nuni_suite::backend::{
    Agreement, Failure, binary, build, build_seeded, checked, compiled, differential,
    programs_agree, render,
};
use nuni_suite::header::test_cases;
use nuni_suite::load;
use nuni_suite::runner::load_case;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Where test `name` compiles its programs.
fn build_dir(name: &str) -> PathBuf {
    repo().join("target/nuni-run").join(name)
}

/// Program `src`, a `Main` module the frontend accepts, built from `roots`.
fn built_from(src: &str, roots: Roots) -> Build {
    let project = load::file(src.as_bytes().to_vec());
    let build = build(&project, roots);
    let main = build.result.modules.iter().find(|m| m.package == 0).expect("Main");
    assert!(build.stages.is_some(), "rejected: {:?}", main.diagnostics);
    build
}

/// Program `src` built from `main`.
fn built(src: &str) -> Build {
    built_from(src, Roots::Main)
}

/// Inspect the wrapper and worker before Perceus can add consuming copies and a chooser.
fn after_trmc(build: &Build) -> Result<Low, Vec<Diagnostic>> {
    let (mono, roots) = build.stages.as_ref().and_then(|s| s.mono.as_ref()).expect("monomorphic");
    let mut low = nuni_middle::lower(mono, roots, &build.result.interner)?;
    nuni_middle::builders(&mut low);
    nuni_middle::trmc(&mut low);
    Ok(low)
}

/// Counted Low of `build` straight from its monomorphic program, unoptimized: what `lower` and
/// the passes after it make of the source as it is written.
fn plain(build: &Build) -> Result<Low, Vec<Diagnostic>> {
    let mut low = after_trmc(build)?;
    nuni_middle::perceus(&mut low);
    nuni_middle::reuse(&mut low);
    Ok(low)
}

/// The Low program of `build`, every stage checked.
fn low(build: &Build) -> Result<&Low, Failure> {
    let stages = build.stages.as_ref().expect("accepted");
    checked(stages)?;
    Ok(stages.low.as_ref().expect("checked to C"))
}

/// A `Main` whose `main` uses `Dep`, a module of a package the application depends on: one
/// the frontend trusts, so it is checked through Types only and kept with its errors.
fn with_dependency(main: &str, dep: &str) -> Project {
    let mut project = load::file(main.as_bytes().to_vec());
    let core =
        project.packages.iter().position(|p| p.name == "elm/core").expect("the core library");
    project.packages.push(Package {
        name: "test/dep".to_owned(),
        direct_deps: vec![core],
        exposed: vec!["Dep".to_owned()],
        modules: vec![ModuleSource {
            name: "Dep".to_owned(),
            bytes: dep.as_bytes().to_vec(),
            in_source_dir: true,
        }],
        ..Package::default()
    });
    let dep = project.packages.len() - 1;
    project.packages[0].direct_deps.push(dep);
    project
}

/// Every `tests/run/` and `tests/core/` program agrees with its `.out` in lowered and monomorphic Core's
/// `eval`, in Low's and in its binary, normal and sanitized.
#[test]
fn every_run_program_agrees_with_its_out_file() {
    let (n, failures) = programs_agree(&repo().join("tests/run"), &build_dir("programs"))
        .expect("tests/programs");
    assert!(n >= 30, "only {n} programs");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every program that exercises the core library does too.
#[test]
fn every_core_program_agrees_with_its_out_file() {
    let (n, failures) = programs_agree(&repo().join("tests/core"), &build_dir("core-programs"))
        .expect("tests/core");
    assert!(n >= 6, "only {n} programs");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Whether `low`'s globals, evaluated in the Low interpreter and released, leave an empty heap
/// with no count broken on the way (B-I6, B-I7): a program built from its monomorphic roots
/// prints nothing, and may run out of fuel.
fn counts_balance(low: &Low) -> Result<(), String> {
    let low = Low { roots: Vec::new(), ..low.clone() };
    match nuni_low::eval_with(&low, Limits { fuel: 200_000, ..Limits::default() }).trap {
        Some(Trap::Internal(why)) => Err(why),
        _ => Ok(()),
    }
}

/// Every bank program the frontend accepts, rooted at every monomorphic definition of its
/// package, keeps each stage's invariants (B-I1–B-I3), and the C compiler accepts the C of
/// every one that reaches it (`-fsyntax-only`).
#[test]
fn the_bank_keeps_every_stages_invariants() {
    let prelude = repo().join("tests/prelude");
    let cases = test_cases(&repo().join("tests/bank")).expect("lists the bank");
    let (mut programs, mut c, mut problems) = (0, 0, Vec::new());
    std::fs::create_dir_all(build_dir("bank")).expect("a build directory");
    for case in &cases {
        let mut project = load_case(case, &prelude).expect("loads").project;
        // The prelude's elm/core is Elm's, whose kernel is JavaScript; nuni's runs.
        for p in project.packages.iter_mut().filter(|p| p.name == "elm/core") {
            *p = nuni_project::core_library::package();
        }
        let Some(stages) = build(&project, Roots::Monomorphic).stages else { continue };
        programs += 1;
        match checked(&stages) {
            Ok(()) => {
                c += 1;
                if let Err(e) = counts_balance(stages.low.as_ref().expect("checked to Low")) {
                    problems.push(format!("{case:?}: {e}"));
                }
                let code = stages.c.as_deref().expect("checked to C");
                let source = build_dir("bank").join("syntax.c");
                if let Err(e) = toolchain::check_syntax(code, &source) {
                    problems.push(format!("{case:?}: the C compiler: {e:?}"));
                }
            }
            Err(Failure::Broken(e)) => problems.push(format!("{case:?}: {e}")),
            Err(Failure::Reported(_)) => {}
        }
    }
    // 256 reach C (B1 CP4); the rest use records, `Float` or kernels B1 lacks.
    assert!(c >= 250, "only {c} bank programs reached C");
    // The bank's accepted programs (469): the backend is never given a rejected one.
    assert!(programs >= 450, "only {programs} bank programs lowered");
    assert!(
        problems.is_empty(),
        "{} of {programs}: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}

/// Raises the first `Int` literal `40` of `f` to `41`, if it has one.
fn raise_a_literal(f: &mut Func) -> bool {
    let Some(a) = f.atoms.iter_mut().find(|a| **a == Atom::Int(40)) else { return false };
    *a = Atom::Int(41);
    true
}

/// Swaps two targets of the first switch of `f`, if it has one.
fn swap_a_switch(f: &mut Func) -> bool {
    let Some(End::Switch { arms, default, .. }) =
        f.blocks.iter_mut().map(|b| &mut b.end).find(|e| matches!(e, End::Switch { .. }))
    else {
        return false;
    };
    match (&mut f.arms[arms.as_usize()], default) {
        ([a, b, ..], _) => std::mem::swap(&mut a.1, &mut b.1),
        ([a], Some(d)) => std::mem::swap(&mut a.1, d),
        _ => return false,
    }
    true
}

/// The Low run is live: a miscompilation injected into final Low, still well formed, makes
/// it disagree with the others.
#[test]
fn a_miscompiled_low_program_makes_the_low_run_disagree() {
    let src = "module Main exposing (main)\n\n\nmain : String\nmain =\n    if 40 + 2 == 42 then\n        \"yes\"\n\n    else\n        \"no\"\n";
    let mut build = built(src);
    let stages = build.stages.as_mut().expect("accepted");
    let dir = build_dir("miscompiled");
    assert_eq!(differential(stages, &dir, &[]), Ok(Agreement::Agree(b"yes\n".to_vec())));
    let original = stages.low.clone().expect("Low");
    let mutations: [fn(&mut Func) -> bool; 2] = [raise_a_literal, swap_a_switch];
    for mutate in mutations {
        let mut low = original.clone();
        assert!(low.funcs.iter_mut().any(mutate), "nothing to mutate");
        assert_eq!(nuni_low::check(&low), Ok(()), "a mutant Low checks");
        stages.low = Some(low);
        let got = differential(stages, &dir, &[]).expect_err("the Low run disagrees");
        assert!(
            got.starts_with("the runs disagree") && got.contains(r#"("low", "no\n")"#),
            "{got}"
        );
    }
}

const DEP_MAIN: &str =
    "module Main exposing (main)\n\nimport Dep\n\n\nmain : String\nmain =\n    Dep.value\n";

#[test]
fn a_trusted_dependencys_non_total_case_is_an_incomplete_match_trap() {
    let dep = "module Dep exposing (value)\n\n\nfromJust : Maybe a -> a\nfromJust m =\n    case m of\n        Just x ->\n            x\n\n\nvalue : String\nvalue =\n    fromJust Nothing\n";
    let build = build(&with_dependency(DEP_MAIN, dep), Roots::Main);
    let stages = build.stages.as_ref().expect("the frontend trusts the case");
    checked(stages).expect("reaches C");
    let agreement = differential(stages, &build_dir("dependency-match"), &[Profile::Normal]);
    let want = b"nuni: trap incomplete-match\nexit 13\n";
    assert_eq!(agreement, Ok(Agreement::Agree(want.to_vec())));
}

#[test]
fn a_trusted_dependencys_type_error_reached_from_main_is_a_backend_diagnostic() {
    let dep = "module Dep exposing (value, unused)\n\n\nvalue : String\nvalue =\n    \"a\" ++ 'c'\n\n\nunused : String\nunused =\n    \"b\" ++ 'd'\n";
    let build = build(&with_dependency(DEP_MAIN, dep), Roots::Main);
    let stages = build.stages.as_ref().expect("the frontend trusts the dependency");
    let Err(Failure::Reported(diagnostics)) = checked(stages) else { panic!("reached C") };
    let [d] = &diagnostics[..] else {
        panic!("one diagnostic, the reached error only: {diagnostics:?}")
    };
    let dep_file = build.result.modules.iter().find(|m| m.name == "Dep").expect("Dep").file;
    let at = &dep.as_bytes()[d.primary.start as usize..d.primary.end as usize];
    assert_eq!(
        (d.kind, d.phase, d.code, d.primary.file),
        (DiagKind::Error, Phase::Backend, codes::UNSUPPORTED, dep_file)
    );
    assert_eq!(at, b"++", "at the first ill-typed expression");
}

/// `Main.main`'s outcome within `limits`, in lowered Core.
fn run(source: &str, limits: Limits) -> Outcome {
    let build = built(source);
    let stages = build.stages.as_ref().expect("accepted");
    nuni_core::eval_with(&stages.core, stages.roots[0], limits)
}

const LOOPS: &str = "module Main exposing (main)\n\n\ndepth : Int -> Int\ndepth n =\n    if n == 0 then\n        0\n\n    else\n        1 + depth (n - 1)\n\n\nloop : Int -> Int -> Int\nloop n acc =\n    if n == 0 then\n        acc\n\n    else\n        loop (n - 1) (acc + 1)\n\n\nmain : String\nmain =\n    String.fromInt (TERM)\n";

#[test]
fn a_tail_call_takes_no_depth_and_others_meet_the_limit() {
    let limits = Limits { depth: 1000, ..Limits::default() };
    let loops = |term: &str| run(&LOOPS.replace("TERM", term), limits);
    assert_eq!(loops("loop 1000000 0"), Outcome { output: b"1000000\n".to_vec(), trap: None });
    assert_eq!(loops("depth 300").trap, None);
    assert_eq!(loops("depth 100000").trap, Some(Trap::Stack));
}

#[test]
fn fuel_and_memory_limits_stop_a_run() {
    let fuel = Limits { fuel: 10_000, ..Limits::default() };
    assert_eq!(run(&LOOPS.replace("TERM", "loop 100 0"), fuel).trap, None);
    assert_eq!(run(&LOOPS.replace("TERM", "loop 100000 0"), fuel).trap, Some(Trap::Fuel));
    let memory = Limits { memory: 1 << 16, ..Limits::default() };
    let lists = |n: u32| LOOPS.replace("TERM", &format!("List.length (List.range 1 {n})"));
    assert_eq!(run(&lists(100), memory).trap, None);
    assert_eq!(run(&lists(100_000), memory).trap, Some(Trap::OutOfMemory));
}

/// `f`, matching `pattern` (over locals `a0`, `a1`, …), lowered and checked: patterns nest as
/// deep as the frontend accepts them, and lowering one is linear (matrices stay narrow).
fn deep_pattern_lowers(pattern: &str) {
    let src = format!(
        "module Main exposing (..)\n\n\nf l =\n    case l of\n        {pattern} ->\n            l\n\n        _ ->\n            l\n"
    );
    lowers_within_60_s(src, "pattern matrices are not linear in the pattern");
}

/// Program `src` built from its monomorphic definitions and its Core checked, failing after
/// 60 s with `why` rather than hanging the suite.
fn lowers_within_60_s(src: String, why: &'static str) {
    let checked = within_60_s(why, move || {
        let build = built_from(&src, Roots::Monomorphic);
        nuni_core::check(&build.stages.expect("accepted").core)
    });
    checked.expect("B-I1");
}

/// What `work` gives, failing after 60 s with `why` rather than hanging the suite.
fn within_60_s<T: Send + 'static>(why: &str, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    rx.recv_timeout(Duration::from_secs(60)).unwrap_or_else(|_| panic!("over 60 s: {why}"))
}

const DEEP: usize = 300_000;

#[test]
fn a_cons_pattern_chain_of_300_000_lowers() {
    let chain: Vec<String> = (0..DEEP).map(|i| format!("a{i}")).collect();
    deep_pattern_lowers(&format!("{}\n            :: rest", chain.join("\n            :: ")));
}

#[test]
fn a_list_pattern_of_300_000_lowers() {
    let elems: Vec<String> = (0..DEEP).map(|i| format!("a{i}")).collect();
    deep_pattern_lowers(&format!("[ {}\n            ]", elems.join("\n            , ")));
}

/// `==` on records of 20,000 fields lowers within 60 s: each field's slot is found in a slot
/// map built once per record type, not rebuilt and sorted per field.
// regress: milestone-3 review N4 (quadratic slot maps)
#[test]
fn equality_on_a_record_of_20_000_fields_lowers() {
    let fields: Vec<String> = (0..20_000).map(|i| format!("f{i} = {i}")).collect();
    let src = format!(
        "module Main exposing (main)\n\n\na =\n    {{ {} }}\n\n\nmain : String\nmain =\n    \
         if a == {{ a | f0 = 1 }} then\n        \"same\"\n\n    else\n        \"different\"\n",
        fields.join(", ")
    );
    lowers_within_60_s(src, "a record's slot map is rebuilt per field");
}

/// Joining and concatenating 100,000 strings, splitting a string of a million `Char`s and
/// searching one for a needle that almost matches everywhere take linear time
/// (eval.string.split), in every run: quadratic copying or searching would take far longer
/// than the bound.
#[test]
fn string_concat_split_and_search_are_linear() {
    let src = "module Main exposing (main)\n\n\npieces : List String\npieces =\n    \
               List.map String.fromInt (List.range 1 100000)\n\n\nmain : String\nmain =\n    \
               String.join \" \"\n        [ String.fromInt (String.length (String.join \",\" pieces))\n        \
               , String.fromInt (String.length (String.concat pieces))\n        \
               , String.fromInt (List.length (String.split \",\" (String.repeat 500000 \"a,\")))\n        \
               , if String.contains (String.repeat 1000 \"a\" ++ \"b\") (String.repeat 500000 \"a\") then \"found\" else \"absent\"\n        \
               ]\n";
    let agreement = within_60_s("string operations are not linear", move || {
        let build = built(src);
        let stages = build.stages.as_ref().expect("accepted");
        checked(stages).expect("checked");
        differential(stages, &build_dir("strings-linear"), &[Profile::Normal])
    });
    // By hand: 1..100000 has 488,895 digits; 99,999 commas join them.
    assert_eq!(agreement, Ok(Agreement::Agree(b"588894 488895 500001 absent\n".to_vec())));
}

/// A list added to at both ends, one prepended to with `++` and a queue take linear time, and the
/// queue no more memory than its elements need. Only the binary runs: eval copies a list whole.
#[test]
fn lists_grow_at_either_end_in_linear_time() {
    let src = r#"module Main exposing (main)


both : Int -> List Int -> List Int
both n xs =
    if n <= 0 then
        xs

    else
        both (n - 1) (List.push n (n :: xs))


before : Int -> List String -> List String
before n xs =
    if n <= 0 then
        xs

    else
        before (n - 1) ([ "a", "b" ] ++ xs)


queue : Int -> List Int -> List Int
queue n xs =
    case xs of
        x :: rest ->
            if n <= 0 then
                xs

            else
                queue (n - 1) (rest ++ [ x + n ])

        [] ->
            xs


main : String
main =
    String.join " "
        (List.map String.fromInt
            [ List.sum (both 400000 [])
            , List.length (before 400000 [])
            , List.sum (queue 20000000 (List.range 1 10))
            ]
        )
"#;
    let build = built(src);
    let c = build.stages.as_ref().expect("accepted").c.as_ref().expect("C");
    let outcome = compiled(c, &build_dir("lists-linear"), Profile::Normal).expect("runs in time");
    // By hand: twice 1..400000; two a turn; 1..10, then 1..20000000 added in all.
    assert_eq!(outcome.output, b"160000400000 800000 200000010000055\n");
}

/// A list in a record too large to be passed in registers is added to in place while no one else
/// holds the record: with the record's
/// other fields read after the push, with the pushes in the arms of an `if`, and in a rule given the
/// record changed, from which one field of the record before is put back afterwards. Copied each
/// time, these lists would be 80 GB in all.
#[test]
fn a_list_in_a_record_grows_in_place() {
    let src = r#"module Main exposing (main)


type alias State =
    { all : List Int, odd : List Int, depth : Int, name : String, a : Int, b : Int, c : Int, d : Int, e : Int }


add : Int -> State -> State
add n state =
    let
        odd =
            if modBy 2 n == 0 then
                state.odd

            else
                List.push (n + state.depth) state.odd
    in
    { state | odd = odd, all = List.push n state.all }


inner : (State -> State) -> State -> State
inner rule state =
    let
        after =
            rule { state | depth = state.depth + 1 }
    in
    if after.depth > 100 then
        after

    else
        { after | depth = state.depth }


addAll : Int -> State -> State
addAll n state =
    if n <= 0 then
        state

    else
        case List.get (modBy 2 n) rules of
            Just rule ->
                addAll (n - 1) (inner (rule n) state)

            Nothing ->
                state


{-| Functions in a list, so that none is inlined.
-}
rules : List (Int -> State -> State)
rules =
    [ add, \n state -> add n (inner (\same -> same) state) ]


main : String
main =
    let
        end =
            addAll 200000 { all = [], odd = [], depth = 1, name = "end", a = 1, b = 2, c = 3, d = 4, e = 5 }
    in
    String.join " " (end.name :: List.map String.fromInt [ List.sum end.all, List.sum end.odd, end.depth, end.a + end.b + end.c + end.d + end.e ])
"#;
    let build = built(src);
    let c = build.stages.as_ref().expect("accepted").c.as_ref().expect("C");
    let begun = std::time::Instant::now();
    let outcome = compiled(c, &build_dir("record-lists"), Profile::Normal).expect("runs in time");
    // By hand: 1..200000; the 100,000 odd ones among them, and 2 for each.
    assert_eq!(outcome.output, b"end 20000100000 10000200000 1 15\n");
    let seconds = begun.elapsed().as_secs_f64();
    assert!(seconds < 5.0, "{seconds:.1} s: the lists are copied");
}

/// `tests/run/StepsInPlace` with 100 times the turns: steps written as functions that return functions, and a rule
/// that asks for the length of the list it added to only in some branch. Copied at each of 200,000 turns, the lists
/// would be 160 GB in all.
#[test]
fn steps_change_their_state_in_place() {
    let src = std::fs::read_to_string(repo().join("tests/run/StepsInPlace.nuni")).expect("read");
    let more = src.replace("rules 2000 start", "rules 200000 start").replace("(full 8)", "(full 16)");
    assert_ne!(src, more);
    let begun = std::time::Instant::now();
    let outcome = compiled(&c_of(&more, &[]), &build_dir("steps-in-place"), Profile::Normal).expect("runs in time");
    // The first: 2^16 leaves, 2^16 - 1 nodes.
    let expected = b"done 131070 with 131071\ndone 46 with 47\nfailed 2 0 with 16\n200000 399995 199999,199996\n1003001000\ndone 5 with 0\n";
    assert_eq!(String::from_utf8_lossy(&outcome.output), String::from_utf8_lossy(expected));
    let seconds = begun.elapsed().as_secs_f64();
    assert!(seconds < 5.0, "{seconds:.1} s: the lists are copied");
}

/// `tests/run/NaturalOrder` with 4,000 times the turns: what is read of a list after it was given to `List.set`, a
/// record made from one just made, and the first elements of a list used after a call on the rest. Copied at each of
/// 2,000,000 turns, the lists would be 320 GB for each of the first two.
#[test]
fn the_natural_order_copies_nothing() {
    let src = std::fs::read_to_string(repo().join("tests/run/NaturalOrder.nuni")).expect("read");
    let more = src.replacen("\n    500\n", "\n    2000000\n", 1);
    assert_ne!(src, more);
    let c = c_of(&more, &[]);
    let begun = std::time::Instant::now();
    let outcome = compiled(&c, &build_dir("natural-order"), Profile::Normal).expect("runs in time");
    // By hand: the numbers up to 2,000,000 were each put where the one read before them had been, and the 1s are left.
    let output = String::from_utf8_lossy(&outcome.output);
    assert!(output.starts_with("2000001020000\n2000001020000\n"), "{output}");
    let seconds = begun.elapsed().as_secs_f64();
    assert!(seconds < 5.0, "{seconds:.1} s: the lists are copied");
}

/// What a program does once, or only on its last turn, is not done at each: a function found by a recursion as long
/// as it is called often, and the length of a list of as many blocks as elements. Done each time, either would take
/// 40,000,000,000 steps.
#[test]
fn what_is_done_once_stays_done_once() {
    let src = r#"module Main exposing (main)


plus : Int -> Int -> Int
plus a b =
    a + b


count : Int -> Int -> Int -> Int
count n seed =
    if n == 0 then
        plus seed

    else
        count (n - 1) (modBy 1000003 (seed * seed + 3))


total : (Int -> Int) -> Int -> Int -> Int
total f n sum =
    if n == 0 then
        sum

    else
        total f (n - 1) (sum + f n)


blocks : Int -> List Int -> List (List Int) -> List (List Int)
blocks n xs saved =
    if n == 0 then
        xs :: saved

    else
        blocks (n - 1) (n :: xs) (xs :: saved)


skip : Int -> List Int -> List Int
skip n xs =
    if n == 0 then
        xs

    else
        skip (n - 1) (List.drop 1 xs)


walk : Int -> List Int -> Int
walk n xs =
    let
        after =
            skip 1 xs
    in
    if n == 1 then
        List.length xs

    else
        walk (n - 1) after


main : String
main =
    let
        first =
            List.head (blocks 200000 [] []) |> Maybe.withDefault []
    in
    String.join " " (List.map String.fromInt [ modBy 2 (total (count 200000 1) 200000 0 * 2), walk 200000 first ])
"#;
    let begun = std::time::Instant::now();
    let outcome = binary_of(src, "done-once", Profile::Normal, &[]).expect("runs in time");
    assert_eq!(outcome.output, b"0 1\n");
    let seconds = begun.elapsed().as_secs_f64();
    assert!(seconds < 5.0, "{seconds:.1} s: done again at each turn");
}

/// The programs `tests/run/Once*` with 200 times the turns: each has something that is done once and takes as long as
/// all the turns together.
#[test]
fn what_takes_long_is_done_once() {
    let expected = [
        ("OncePushed", "1"),
        ("OnceMeasured", "200016"),
        ("OnceHeld", "400000"),
        ("OnceWorkedOut", "20000300000"),
        ("OnceTaken", "200000"),
    ];
    for (name, expected) in expected {
        let src = std::fs::read_to_string(repo().join(format!("tests/run/{name}.nuni"))).expect("read");
        let more = src.replace("1000", "200000");
        assert_ne!(src, more);
        let begun = std::time::Instant::now();
        let outcome = binary_of(&more, name, Profile::Normal, &[]).expect("runs in time");
        assert_eq!(String::from_utf8_lossy(&outcome.output), format!("{expected}\n"), "{name}");
        let seconds = begun.elapsed().as_secs_f64();
        assert!(seconds < 5.0, "{name}: {seconds:.1} s");
    }
}

/// `tests/run/functions_worked_out` writes its lines in the order its effects come in, each once. They go to
/// stderr, which its `.out` file does not have.
#[test]
fn what_works_out_a_function_is_done_in_its_turn() {
    let src = std::fs::read_to_string(repo().join("tests/run/functions_worked_out.nuni")).expect("read");
    let (code, output, lines) = run_with(&binary_at(&src, "worked-out", Profile::Normal), RUN, None);
    assert_eq!((code, &output[..]), (Some(0), "7 7 22 1969\n"));
    assert_eq!(lines, "condition: True\nargument: 7\nsecond: 4\nfirst: 3\nfirst: 5\nthen: 6\n");
}

/// What a function does before it returns a function is done though that is never called: here it ends the program,
/// before anything is written.
#[test]
fn work_before_a_function_is_not_put_off() {
    let src = PAST_THE_STACK.split("main : String").next().expect("a head").to_string()
        + "make : Int -> Int -> Int\nmake n =\n    let\n        far =\n            depth n\n    in\n    \\x -> far + x\n\n\n\
           main : String\nmain =\n    let\n        f =\n            make 1000000000\n\n        isCalled =\n            \
           Debug.log \"here\" False\n    in\n    if isCalled then\n        String.fromInt (f 1)\n\n    else\n        \"done\"\n";
    let outcome = binary_of(&src, "not-put-off", Profile::Normal, &[]).expect("a trap");
    assert_eq!((outcome.trap, &outcome.output[..]), (Some(Trap::Stack), &b""[..]));
}

/// A state passed on out of an object with something the next function only looks at is held once,
/// so its lists are changed in place: `Done found after -> next found after`. Copied each time, they
/// would be 640 GB in all.
#[test]
fn a_state_passed_on_beside_what_is_only_looked_at_changes_in_place() {
    let src = r#"module Main exposing (main)


type Step a
    = Done a State
    | Failed String


type alias State =
    { slots : List Int, seen : List Int }


andThen : (a -> State -> Step b) -> (State -> Step a) -> State -> Step b
andThen next step state =
    case step state of
        Done found after ->
            next found after

        Failed problem ->
            Failed problem


name : Int -> Int -> State -> Step String
name turns place state =
    if turns > 0 then
        case name (turns - 1) place state of
            Done found after ->
                Done found { after | seen = List.push turns after.seen }

            Failed problem ->
                Failed problem

    else if place < 0 then
        Failed "no place"

    else
        Done (String.fromInt place) { state | seen = List.push place state.seen }


{-| Only looks at what was found, and changes the state. It calls itself, so that it stays a function.
-}
write : Int -> Int -> String -> State -> Step Int
write turns place found state =
    if turns > 0 then
        case write (turns - 1) place found state of
            Done _ after ->
                Done place { after | slots = List.set place (String.length found) after.slots }

            Failed problem ->
                Failed problem

    else if String.isEmpty found then
        Failed "no name"

    else
        Done place { state | slots = List.set place (String.length found) state.slots }


turn : Int -> State -> Step Int
turn place state =
    if place < 0 then
        Done place state

    else
        case (name 1 place |> andThen (write 1 place)) state of
            Done _ after ->
                turn (place - 1) after

            Failed problem ->
                Failed problem


main : String
main =
    case turn 199999 { slots = List.repeat 200000 0, seen = [] } of
        Done _ end ->
            String.fromInt (List.sum end.slots) ++ " " ++ String.fromInt (List.length end.seen)

        Failed problem ->
            problem
"#;
    let build = built(src);
    let c = build.stages.as_ref().expect("accepted").c.as_ref().expect("C");
    let begun = std::time::Instant::now();
    let outcome = compiled(c, &build_dir("passed-state"), Profile::Normal).expect("runs in time");
    // By hand: the digits of 0..199999, and two for each of them.
    assert_eq!(outcome.output, b"1088890 400000\n");
    let seconds = begun.elapsed().as_secs_f64();
    assert!(seconds < 4.0, "{seconds:.1} s: the lists are copied");
}

/// A primitive the core library declares but eval does not know, made by renaming one in
/// lowered Core.
#[test]
fn a_primitive_eval_lacks_is_an_internal_trap_not_a_panic() {
    let src = "module Main exposing (main)\n\n\nmain : String\nmain =\n    \
               String.fromInt (String.length \"abc\")\n";
    let build = built(src);
    let stages = build.stages.as_ref().expect("accepted");
    let mut core = stages.core.clone();
    let length = core.primitives.iter_mut().find(|p| *p == "String.length");
    *length.expect("`String.length` is used") = "String.unknown".to_owned();
    let trap = nuni_core::eval_with(&core, stages.roots[0], Limits::default()).trap;
    assert_eq!(trap, Some(Trap::Internal("eval has no primitive `String.unknown`".to_owned())));
}

/// Polymorphic recursion, which the frontend rejects, made by hand in lowered Core:
/// `grow : a -> Int` calls `stop ( x, x )`, and that use becomes `grow` at `( a, a )`, so `grow`
/// at `a` needs it at `( a, a )`, which needs it at `( ( a, a ), ( a, a ) )`, without end. The
/// flow of types has a cycle that grows, reported at the use before any copy is made
/// (types.termination).
#[test]
fn polymorphic_recursion_is_a_type_that_grows() {
    let src = "module Main exposing (main)\n\n\ngrow : a -> Int\ngrow x =\n    stop ( x, x )\n\n\nstop : b -> Int\nstop y =\n    0\n\n\nmain : String\nmain =\n    String.fromInt (grow 1)\n";
    let build = built(src);
    let names = &build.result.interner;
    let stages = build.stages.as_ref().expect("accepted");
    let mut core = stages.core.clone();
    let named = |core: &nuni_core::Core, name: &str| {
        let d = core.defs.iter_enumerated().find(|(_, d)| names.resolve(d.site.name) == name);
        d.map(|(id, _)| id).expect(name)
    };
    let (grow, stop) = (named(&core, "grow"), named(&core, "stop"));
    let body = &mut core.defs[grow].body;
    let call = body.exprs.iter_mut().find(|e| matches!(e, Expr::Global(d, _) if *d == stop));
    let Some(Expr::Global(d, _)) = call else { panic!("`grow` calls `stop`") };
    *d = grow;
    assert_eq!(nuni_core::check(&core), Ok(()), "well-typed Core (B-I1)");
    let Err(diagnostics) = nuni_middle::monomorphize(&core, &stages.roots, names) else {
        panic!("monomorphization ended");
    };
    let [d] = &diagnostics[..] else { panic!("{diagnostics:?}") };
    assert_eq!((d.kind, d.phase, d.code), (DiagKind::Error, Phase::Backend, codes::GROWING_TYPE));
    let want = "`grow` needs a copy of itself at `( a, a )` for its copy at `a`";
    assert!(d.message.starts_with(want), "{}", d.message);
    assert_eq!(&src[d.primary.start as usize..d.primary.end as usize], "stop");
}

/// The one diagnostic of program `src`, which the frontend accepts and the backend rejects.
fn backend_rejects(src: &str) -> nuni_base::Diagnostic {
    let build = built(src);
    let Err(Failure::Reported(diagnostics)) = checked(build.stages.as_ref().expect("accepted"))
    else {
        panic!("reached C")
    };
    let [d] = &diagnostics[..] else { panic!("{diagnostics:?}") };
    d.clone()
}

/// Polymorphic recursion through an instance, which type-checks (the instance's context
/// gives `Size (List (List a))` from `Size a`): `size` on `List a` uses `size` on
/// `List (List a)`, the instance at `List a`, without end (types.termination).
#[test]
fn polymorphic_recursion_through_an_instance_is_a_type_that_grows() {
    let src = "module Main exposing (main)\n\n\nclass Size a where\n    size : a -> Int\n\n\ninstance Size Int where\n    size _ =\n        1\n\n\ninstance Size a => Size (List a) where\n    size xs =\n        case xs of\n            [] ->\n                0\n\n            _ :: rest ->\n                size [ rest ]\n\n\nmain : String\nmain =\n    String.fromInt (size [ 1 ])\n";
    let d = backend_rejects(src);
    assert_eq!((d.phase, d.code), (Phase::Backend, codes::GROWING_TYPE));
    let want = "`size` needs a copy of itself at `List a` for its copy at `a`";
    assert!(d.message.starts_with(want), "{}", d.message);
    assert_eq!(&src[d.primary.start as usize..d.primary.end as usize], "size");
}

/// Growth across two definitions: `Size (Maybe a)`'s `size` calls `deeper` at `a`, which uses
/// `size` at `Maybe (Maybe a)`, the instance at `Maybe a` (types.termination).
#[test]
fn growth_across_two_definitions_is_a_type_that_grows() {
    let src = "module Main exposing (main)\n\n\nclass Size a where\n    size : a -> Int\n\n\ninstance Size Int where\n    size _ =\n        1\n\n\ninstance Size a => Size (Maybe a) where\n    size m =\n        deeper m\n\n\ndeeper : Size a => Maybe a -> Int\ndeeper m =\n    size (Just m)\n\n\nmain : String\nmain =\n    String.fromInt (size (Just 1))\n";
    let d = backend_rejects(src);
    assert_eq!((d.phase, d.code), (Phase::Backend, codes::GROWING_TYPE));
    let want = "`size` is needed at `Maybe a` for a copy of `deeper` at `a`, and that leads back";
    assert!(d.message.starts_with(want), "{}", d.message);
    assert_eq!(&src[d.primary.start as usize..d.primary.end as usize], "size");
}

/// An instance whose method would grow, which nothing resolves to, needs no copy: the flow of
/// types follows what the program's types reach (types.termination).
#[test]
fn a_growing_instance_nothing_resolves_to_is_no_cycle() {
    let src = "module Main exposing (main)\n\n\nclass Size a where\n    size : a -> Int\n\n\ninstance Size Int where\n    size _ =\n        1\n\n\ninstance Size a => Size (List a) where\n    size xs =\n        size [ xs ]\n\n\nmain : String\nmain =\n    String.fromInt (size 7)\n";
    let agreement = differential(
        built(src).stages.as_ref().expect("accepted"),
        &build_dir("growing-unused"),
        &[Profile::Normal],
    );
    assert_eq!(agreement, Ok(Agreement::Agree(b"1\n".to_vec())));
}

/// A match whose decision tree is exponential in its columns: row `k` of `N / 2` tests fields
/// `k` and `N - 1 - k` of a constructor of `N` `Bool`s (at `N = 24` the whole tree is a
/// million nodes, still small enough to fail rather than exhaust memory). Past its budget
/// it is compiled clause by clause, linear in the patterns, and still takes the first clause
/// that matches, in lowered and monomorphic Core. Clause 1 is guarded by a false guard: the
/// clauses before it are one small tree, those after it clause by clause.
#[test]
fn an_exponential_match_is_compiled_clause_by_clause() {
    const N: usize = 24;
    let mut src = format!(
        "module Main exposing (main)\n\n\ntype T\n    = T {}\n\n\nf : T -> Int\nf t =\n    case t of\n",
        vec!["Bool"; N].join(" ")
    );
    for k in 0..N / 2 {
        let row: Vec<&str> =
            (0..N).map(|j| if j == k || j == N - 1 - k { "True" } else { "_" }).collect();
        src.push_str(&format!("        T {} ->\n            {k}\n\n", row.join(" ")));
    }
    src.push_str(&format!("        _ ->\n            {}\n\n\n", N / 2));
    // Inputs: one row's two fields; the second row's plus the first's left half; all false; all
    // true.
    let inputs: [Vec<bool>; 4] = [
        (0..N).map(|j| j == 7 || j == N - 8).collect(),
        (0..N).map(|j| j == 0 || j == 1 || j == N - 2).collect(),
        vec![false; N],
        vec![true; N],
    ];
    let first_match =
        |v: &[bool]| (0..N / 2).find(|&k| v[k] && v[N - 1 - k]).unwrap_or(N / 2);
    let mut terms = Vec::new();
    let mut want = String::new();
    for v in &inputs {
        let fields: Vec<&str> = v.iter().map(|&b| if b { "True" } else { "False" }).collect();
        terms.push(format!("String.fromInt (f (T {}))", fields.join(" ")));
        want.push_str(&format!("{},", first_match(v)));
    }
    src.push_str(&format!("main : String\nmain =\n    {} ++ \",\"\n", terms.join(" ++ \",\" ++ ")));
    want.push('\n');

    let build = built(&src);
    let stages = build.stages.as_ref().expect("accepted");
    let m = build.result.modules.iter().find(|m| m.package == 0).expect("Main");
    let f = stages.core.def(m.id, DefIndex(0)).expect("f");
    let size = stages.core.defs[f].body.exprs.len();
    assert!(size < 10_000, "`f` has {size} nodes: its decision tree was not cut off");
    let agreement = differential(stages, &build_dir("exponential-match"), &[Profile::Normal]);
    assert_eq!(agreement, Ok(Agreement::Agree(want.into_bytes())));
}

/// `h` copied at 2^12 types, each copy a 300-element list: 4,095 instances (round 1 counted
/// instances, and let 65,536 of a bigger body take 3.87 GB), but about 2.5 million nodes, past
/// the work budget for a program this size. As top-level definitions and as `let`s, so `let`
/// copies count too.
// regress: B1-CP3-R1-B1
#[test]
fn regress_monomorphization_counts_the_nodes_it_makes() {
    let ints: Vec<String> = (0..300).map(|i| i.to_string()).collect();
    let h = format!("h x =\n    List.length [ {} ]\n", ints.join(", "));
    let level = |i: usize| format!("f{i} x =\n    h x + f{} (Just x) + f{} [ x ]\n", i - 1, i - 1);
    let mut top = format!(
        "module Main exposing (main)\n\n\nh : a -> Int\n{h}\n\nf0 : a -> Int\nf0 x =\n    h x\n\n\n"
    );
    for i in 1..=12 {
        top.push_str(&format!("f{i} : a -> Int\n{}\n\n", level(i)));
    }
    top.push_str("main : String\nmain =\n    String.fromInt (f12 0)\n");
    let indent = |s: String| s.lines().map(|l| format!("        {l}\n")).collect::<String>();
    let mut local =
        String::from("module Main exposing (main)\n\n\nmain : String\nmain =\n    let\n");
    local.push_str(&indent(h.clone()));
    local.push_str(&indent("f0 x =\n    h x\n".to_owned()));
    for i in 1..=12 {
        local.push_str(&indent(level(i)));
    }
    local.push_str("    in\n    String.fromInt (f12 0)\n");
    for src in [top, local] {
        let build = built(&src);
        let Err(Failure::Reported(diagnostics)) = low(&build) else {
            panic!("monomorphization made every copy");
        };
        let codes: Vec<_> = diagnostics.iter().map(|d| (d.kind, d.code)).collect();
        assert_eq!(codes, [(DiagKind::Limit, codes::INSTANCE_LIMIT)]);
    }
}

/// The functions of `low` from code named `name`.
fn funcs<'l>(result: &ProjectResult, low: &'l Low, name: &str) -> Vec<&'l Func> {
    low.funcs.iter().filter(|f| result.interner.resolve(f.site.name) == name).collect()
}

/// A heap object's header holds an 8-bit tag and an 8-bit count of pointers: a union of 256
/// constructors with fields, a constructor or a tuple of 255 fields held by pointer and a
/// closure of 255 such captures fit; one more is a `Limit` (9006).
#[test]
fn header_widths_are_limits_past_them_and_fine_up_to_them() {
    let constructors = |n: usize| {
        let ctors: Vec<String> = (0..n).map(|k| format!("C{k} Int")).collect();
        format!(
            "module Main exposing (main)\n\n\ntype T\n    = {}\n\n\nmain : String\nmain =\n    \
             case C{} 7 of\n        C0 x ->\n            String.fromInt x\n\n        _ ->\n            \"other\"\n",
            ctors.join("\n    | "),
            n - 1
        )
    };
    let fields = |n: usize| {
        let strings: Vec<String> = (0..n).map(|k| format!("\"{k}\"")).collect();
        format!(
            "module Main exposing (main)\n\n\ntype T\n    = T {}\n\n\nfirst : T -> String\nfirst t =\n    \
             case t of\n        T a {} ->\n            a\n\n\nmain : String\nmain =\n    first (T {})\n",
            vec!["String"; n].join(" "),
            vec!["_"; n - 1].join(" "),
            strings.join(" ")
        )
    };
    let captures = |n: usize| {
        let lets: String =
            (0..n).map(|k| format!("        s{k} =\n            String.fromInt {k}\n\n")).collect();
        let uses: Vec<String> = (0..n).map(|k| format!("s{k}")).collect();
        format!(
            "module Main exposing (main)\n\n\nmain : String\nmain =\n    let\n{lets}        \
             f x =\n            {} ++ x\n    in\n    f \"!\"\n",
            uses.join(" ++ ")
        )
    };
    // Constants, which only a `let` holds, never a `case`: a constructor of literals is
    // static data, and its header is checked all the same.
    let constant_constructor = |n: usize| {
        let ctors: Vec<String> = (0..n).map(|k| format!("C{k} Int")).collect();
        format!(
            "module Main exposing (main)\n\n\ntype T\n    = {}\n\n\nmain : String\nmain =\n    \
             let\n        t =\n            C{} 7\n    in\n    \"t\"\n",
            ctors.join("\n    | "),
            n - 1
        )
    };
    let record = |n: usize| {
        let fields: Vec<String> = (0..n).map(|k| format!("f{k} = \"{k}\"")).collect();
        format!(
            "module Main exposing (main)\n\n\nmain : String\nmain =\n    let\n        r =\n            \
             {{ {} }}\n    in\n    \"r\"\n",
            fields.join(", ")
        )
    };
    let constant_fields = |n: usize| {
        let strings: Vec<String> = (0..n).map(|k| format!("\"{k}\"")).collect();
        format!(
            "module Main exposing (main)\n\n\ntype T\n    = T {}\n\n\nmain : String\nmain =\n    \
             let\n        t =\n            T {}\n    in\n    \"t\"\n",
            vec!["String"; n].join(" "),
            strings.join(" ")
        )
    };
    for (what, source, fits) in [
        ("constructors", &constructors as &dyn Fn(usize) -> String, 256),
        ("fields", &fields, 255),
        ("captures", &captures, 255),
        ("a constant's constructor", &constant_constructor, 256),
        ("a constant's fields", &constant_fields, 255),
        ("a record's fields", &record, 255),
    ] {
        let fit = built(&source(fits));
        assert!(plain(&fit).is_ok(), "{what}: {fits} fit: {:?}", plain(&fit).err());
        let past = built(&source(fits + 1));
        let Err(d) = plain(&past) else { panic!("{what}: {} fit", fits + 1) };
        let codes: Vec<_> = d.iter().map(|d| (d.kind, d.code)).collect();
        assert_eq!(codes, [(DiagKind::Limit, codes::HEADER_LIMIT)], "{what}: {d:?}");
    }
}

/// A local recursive function is lambda-lifted: a function called directly, its self tail
/// call a jump to its entry, never a closure of itself. A top-level one loops alike.
#[test]
fn recursive_functions_are_lifted_and_their_self_tail_calls_loop() {
    let src = "module Main exposing (main)\n\n\ncount : Int -> Int -> Int\ncount n acc =\n    \
               if n == 0 then\n        acc\n\n    else\n        count (n - 1) (acc + n)\n\n\n\
               main : String\nmain =\n    let\n        go n acc =\n            if n == 0 then\n                \
               acc\n\n            else\n                go (n - 1) (acc + 2)\n    in\n    \
               String.fromInt (go 10 (count 10 0))\n";
    let build = built(src);
    let (result, low) = (&build.result, &plain(&build).expect("reaches C"));
    for name in ["go", "count"] {
        let [f] = funcs(result, low, name)[..] else { panic!("one `{name}`") };
        let ends = f.blocks.iter().map(|b| b.end);
        let loops = ends.filter(|e| matches!(e, End::Jump(BlockId::ENTRY, _))).count();
        assert_eq!(loops, 1, "`{name}` jumps to its entry once");
        let made = |s: &Stmt| matches!(s, Stmt::Let { op: Op::Call(..) | Op::Closure(..), .. });
        assert!(!f.stmts.iter().any(made), "`{name}`");
    }
    let main = funcs(result, low, "main");
    let callee = |s: &Stmt| match s {
        Stmt::Let { op: Op::Call(f, _), .. } => {
            Some(result.interner.resolve(low.funcs[*f].site.name))
        }
        _ => None,
    };
    let calls = main[0].stmts.iter().filter_map(callee).filter(|&n| n == "go" || n == "count");
    assert_eq!(calls.count(), 2, "`main` calls `go` and `count` directly");
}

/// A saturated `::`, infix or prefix, is a constructor, made in place; an unsaturated `(::)` is a
/// function still.
#[test]
fn a_saturated_cons_is_a_constructor() {
    let src = "module Main exposing (main)\n\n\npair : Int -> List Int -> List Int\npair x xs =\n    \
               x :: (::) (x + 1) xs\n\n\nmain : String\nmain =\n    \
               String.fromInt (List.length (List.foldl (::) [] (pair 1 [ 3 ])))\n";
    let build = built(src);
    let (result, low) = (&build.result, &plain(&build).expect("reaches C"));
    let [pair] = funcs(result, low, "pair")[..] else { panic!("one `pair`") };
    let ops: Vec<Op> = pair
        .stmts
        .iter()
        .filter_map(|s| match *s {
            Stmt::Let { op, .. } => Some(op),
            _ => None,
        })
        .collect();
    // A single Cons may prepend several elements. Count elements, excluding the
    // final two operands which pass the existing tail and its position.
    let cons: usize = ops
        .iter()
        .map(|op| match op {
            Op::Cons(cell, args) => {
                assert_eq!((cell.width, cell.pointers), (1, 0));
                pair.atoms(*args).len() - 2
            }
            _ => 0,
        })
        .sum();
    assert_eq!(cons, 2, "{ops:?}");
    assert!(!ops.iter().any(|op| matches!(op, Op::Call(..) | Op::Apply(..))), "{ops:?}");
    let main = funcs(result, low, "main");
    let closure = |s: &Stmt| matches!(s, Stmt::Let { op: Op::Closure(..), .. });
    assert!(main[0].stmts.iter().any(closure), "`(::)` passed to `foldl` is a closure");
    let stages = build.stages.as_ref().expect("accepted");
    let agreement = differential(stages, &build_dir("cons"), &[]);
    assert_eq!(agreement, Ok(Agreement::Agree(b"3\n".to_vec())));
}

/// Natural recursion under constructors, the shapes TRMC takes: a map, a filter, two
/// constructors over a call (`intersperse`), a tree built down its right spine; and, not
/// sites, a call whose constructor holds one made after it (regress: a site's chain is
/// checked link by link) and a call under an addition.
const UNDER_CONSTRUCTORS: &str = "module Main exposing (main)\n\n\n\
type Tree\n    = Leaf\n    | Node Tree Int Tree\n\n\n\
double : List Int -> List Int\ndouble xs =\n    case xs of\n        [] ->\n            []\n\n        \
x :: rest ->\n            2 * x :: double rest\n\n\n\
odds : List Int -> List Int\nodds xs =\n    case xs of\n        [] ->\n            []\n\n        \
x :: rest ->\n            if modBy 2 x == 1 then\n                x :: odds rest\n\n            \
else\n                odds rest\n\n\n\
weave : Int -> List Int -> List Int\nweave sep xs =\n    case xs of\n        \
x :: y :: rest ->\n            x :: sep :: weave sep (y :: rest)\n\n        _ ->\n            xs\n\n\n\
spine : Int -> Tree\nspine n =\n    if n == 0 then\n        Leaf\n\n    else\n        \
Node (Node Leaf n Leaf) n (spine (n - 1))\n\n\n\
lean : Int -> Tree\nlean n =\n    if n == 0 then\n        Leaf\n\n    else\n        \
Node (lean (n - 1)) n (Node Leaf n Leaf)\n\n\n\
total : Tree -> Int\ntotal t =\n    case t of\n        Leaf ->\n            0\n\n        \
Node l n r ->\n            total l + n + total r\n\n\n\
show : List Int -> String\nshow xs =\n    String.join \",\" (List.map String.fromInt xs)\n\n\n\
main : String\nmain =\n    \
show (double [ 1, 2, 3 ]) ++ \" \" ++ show (odds [ 1, 2, 3, 4, 5 ]) ++ \" \" \
++ show (weave 0 [ 7, 8, 9 ]) ++ \" \" ++ String.fromInt (total (spine 4) + total (lean 3))\n";

/// Each function whose recursive call sits under constructors becomes a wrapper and a worker:
/// the worker loops through its entry, adding to a block or filling holes. The programs
/// agree in every run, the heap empty at the end.
#[test]
fn recursion_under_constructors_loops() {
    let build = built(UNDER_CONSTRUCTORS);
    let (result, low) = (&build.result, &after_trmc(&build).expect("lowers"));
    for name in ["double", "odds", "weave", "spine"] {
        let [wrapper, worker] = funcs(result, low, name)[..] else { panic!("`{name}` split") };
        let calls = |f: &Func| {
            f.stmts.iter().filter(|s| matches!(s, Stmt::Let { op: Op::Call(..), .. })).count()
        };
        assert_eq!(calls(wrapper), 1, "`{name}`'s wrapper runs its worker");
        assert_eq!(calls(worker), 0, "`{name}`'s worker calls nothing");
        if name == "spine" {
            assert!(worker.stmts.iter().any(|s| matches!(s, Stmt::Store { .. })), "{name}");
        } else {
            assert!(
                worker.stmts.iter().any(|s| matches!(s, Stmt::Let { op: Op::Add(..), .. })),
                "{name}"
            );
            assert!(
                worker.stmts.iter().any(|s| matches!(s, Stmt::Let { op: Op::Built(..), .. })),
                "{name}"
            );
        }
        let loops = worker.blocks.iter().any(|b| matches!(b.end, End::Jump(BlockId::ENTRY, _)));
        assert!(loops, "`{name}`'s worker loops");
    }
    for name in ["lean", "total"] {
        let fills = |f: &&Func| f.stmts.iter().any(|s| matches!(s, Stmt::Store { .. }));
        let all = funcs(result, low, name);
        assert!(!all.is_empty() && !all.iter().any(fills), "`{name}` has no site");
    }
    let stages = build.stages.as_ref().expect("accepted");
    let agreement = differential(stages, &build_dir("trmc"), &[Profile::Normal, Profile::Sanitize]);
    let want = b"2,4,6 1,3,5 7,0,8,0,9 32\n".to_vec();
    assert_eq!(agreement, Ok(Agreement::Agree(want)));
}

/// A variable bound to a literal is the literal wherever it is used, so no closure captures
/// it; one bound to a computed value is captured.
#[test]
fn a_variable_bound_to_a_literal_is_never_captured() {
    let src = "module Main exposing (main)\n\n\nmain : String\nmain =\n    let\n        k =\n            \
               3\n\n        s =\n            String.fromInt k\n\n        f x =\n            \
               String.fromInt (x + k) ++ s\n    in\n    f 4\n";
    let build = built(src);
    let (result, low) = (&build.result, &plain(&build).expect("reaches C"));
    let lambda = low.funcs.iter().find(|f| f.arity() == 1 && f.captured == 1);
    let lambda = lambda.unwrap_or_else(|| panic!("a lambda capturing `s` alone: {low:#?}"));
    assert_eq!(result.interner.resolve(lambda.vars[VarId(0)].name), "s");
}

/// Records, a deep update and a punned field among them, reach C and run.
#[test]
fn records_and_nested_updates_run() {
    let src = "module Main exposing (main)\n\n\nmain : String\nmain =\n    let\n        n =\n            \
               \"a\"\n\n        r =\n            { u = { n = n } }\n\n        u =\n            r.u\n    in\n    { r | u = { u | n = \"b\" } }.u.n\n";
    let build = built(src);
    let stages = build.stages.as_ref().expect("accepted");
    low(&build).expect("reaches C");
    assert_eq!(
        differential(stages, &build_dir("records"), &[]),
        Ok(Agreement::Agree(b"b\n".to_vec()))
    );
}

/// The C of a records program does not depend on the numbering of symbols (I12): field
/// order, slots and comparisons follow names.
#[test]
fn a_records_programs_c_is_the_same_under_any_symbol_numbering() {
    let src = std::fs::read(repo().join("tests/run/records_elm.nuni")).expect("the program");
    let project = load::file(src);
    let c = |seed| build_seeded(&project, Roots::Main, seed).c().map(str::to_owned);
    let want = c(None).expect("reaches C");
    for seed in [7, 8] {
        assert!(c(Some(seed)).as_deref() == Some(&want[..]), "seed {seed} changes the C");
    }
}

/// Program `src` built under `profile` with `defines` (the runtime's test switches) in
/// `target/nuni-run/<stem>/`, run.
fn binary_of(src: &str, stem: &str, profile: Profile, defines: &[&str]) -> Result<Outcome, String> {
    compiled(&c_of(src, defines), &build_dir(stem), profile)
}

/// The C of program `src` with `defines` first.
fn c_of(src: &str, defines: &[&str]) -> String {
    let build = built(src);
    let c: String = defines.iter().map(|d| format!("#define {d}\n")).collect();
    low(&build).expect("reaches C");
    c + build.c().expect("checked to C")
}

const PAST_THE_STACK: &str = "module Main exposing (main)\n\n\ndepth : Int -> Int\ndepth n =\n    \
                    if n == 0 then\n        0\n\n    else\n        \
                    modBy 1000003 (depth (n - 1) * 3 + 1)\n\n\nmain : String\nmain =\n    \
                    String.fromInt (depth 1000000000)\n";

/// Recursion past the stack ends in the stack trap, from the runtime's guard region, with
/// and without the sanitizers (whose own fault handler steps aside). Deep enough that gcc
/// unrolling the recursion (four levels to a 16-byte frame) does not make it fit.
#[test]
fn deep_recursion_is_the_stack_trap_with_and_without_the_sanitizers() {
    for (profile, stem) in [(Profile::Normal, "deep"), (Profile::Sanitize, "deep-sanitize")] {
        let outcome = binary_of(PAST_THE_STACK, stem, profile, &[]).expect("a trap");
        assert_eq!(outcome.trap, Some(Trap::Stack), "{profile:?}");
    }
}

/// A 1 MiB stack for the program's thread: far less than a million frames take.
const SMALL_STACK: &str = "NUNI_STACK_BYTES ((size_t)1 << 20)";

/// The numbers 1 to a million, through `f`, a function of `List Int` that the program
/// defines after `main`, summed.
fn over_a_million(f: &str, defs: &str) -> String {
    format!(
        "module Main exposing (main)\n\n\nmain : String\nmain =\n    \
         String.fromInt (({f}) (List.range 1 1000000))\n\n\n{defs}"
    )
}

/// Natural recursion under constructors runs in constant stack (TRMC): a map and a filter,
/// written by hand and the library's, over a million elements on a 1 MiB stack, with and
/// without the sanitizers; a recursion under an addition, not a constructor, takes a frame per
/// element and ends in the stack trap there.
#[test]
fn recursion_under_constructors_runs_on_a_small_stack() {
    let mapped = over_a_million(
        "sum << List.filter (\\x -> modBy 3 x == 0) << List.map (\\x -> x + 1) << double",
        "double : List Int -> List Int\ndouble xs =\n    case xs of\n        [] ->\n            []\n\n        \
         x :: rest ->\n            2 * x :: double rest\n\n\n\
         sum : List Int -> Int\nsum =\n    List.foldl (+) 0\n",
    );
    // 2x + 1 for x in 1..=1e6 is a multiple of 3 when x is 1 modulo 3.
    let want: i64 = (1..=1_000_000i64).map(|x| 2 * x + 1).filter(|y| y % 3 == 0).sum();
    let deep = over_a_million(
        "sum",
        "sum : List Int -> Int\nsum xs =\n    case xs of\n        [] ->\n            0\n\n        \
         x :: rest ->\n            modBy 1000003 (x + 3 * sum rest)\n",
    );
    for (profile, stem) in
        [(Profile::Normal, "small-stack"), (Profile::Sanitize, "small-stack-san")]
    {
        let outcome = binary_of(&mapped, stem, profile, &[SMALL_STACK]);
        assert_eq!(
            outcome.map(|o| render(&o)),
            Ok(format!("{want}\n").into_bytes()),
            "{profile:?}"
        );
        let outcome = binary_of(&deep, &format!("{stem}-deep"), profile, &[SMALL_STACK]);
        assert_eq!(outcome.map(|o| o.trap), Ok(Some(Trap::Stack)), "{profile:?}");
    }
}

/// The C of `tests/host/Steps.nuni` is that of the same program with its `andThen`s written out,
/// but for the names of variables and the numbers of strings.
#[test]
fn a_do_compiles_to_what_its_steps_do_by_hand() {
    let code = |name: &str| {
        let src = std::fs::read_to_string(repo().join("tests/host").join(name)).unwrap();
        let build = built(&src);
        without_names(build.stages.as_ref().and_then(|s| s.c.as_ref()).expect("C"))
    };
    let (with, by_hand) = (code("Steps.nuni"), code("StepsByHand.nuni"));
    let differ = with.lines().zip(by_hand.lines()).find(|(a, b)| a != b);
    assert!(with == by_hand, "{differ:?}");
}

/// The program with each string's text for its number, and `nu_v1` for `nu_v1_name`.
fn without_names(c: &str) -> String {
    let id = |word: &str| -> Option<String> {
        let rest = word.strip_prefix("nu_")?;
        let digits = rest.get(1..)?.bytes().take_while(u8::is_ascii_digit).count();
        (digits > 0).then(|| rest[..=digits].to_owned())
    };
    let mut strings = std::collections::HashMap::new();
    let mut lines = Vec::new();
    for line in c.lines() {
        match line.split_once("} nu_s").and_then(|(_, rest)| rest.split_once(" = ")) {
            Some((number, text)) => {
                strings.insert(format!("s{number}"), text);
            }
            None => lines.push(line),
        }
    }
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::new();
    for line in lines {
        let mut rest = line;
        while !rest.is_empty() {
            let word = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            if word == 0 {
                let other = rest.find(is_word).unwrap_or(rest.len());
                out.push_str(&rest[..other]);
                rest = &rest[other..];
                continue;
            }
            match id(&rest[..word]) {
                Some(id) => out.push_str(strings.get(&id).copied().unwrap_or(&id)),
                None => out.push_str(&rest[..word]),
            }
            rest = &rest[word..];
        }
        out.push('\n');
    }
    out
}

/// Dropping a list of ten million elements takes no frame per element: it runs on a 1 MiB
/// stack, with and without the sanitizers.
#[test]
fn a_long_list_drops_on_a_small_stack() {
    let src = "module Main exposing (main)\n\n\nmain : String\nmain =\n    \
               String.fromInt (List.length (List.range 1 10000000))\n";
    for (profile, stem) in [(Profile::Normal, "long-drop"), (Profile::Sanitize, "long-drop-san")] {
        let outcome = binary_of(src, stem, profile, &[SMALL_STACK]);
        assert_eq!(outcome.map(|o| render(&o)), Ok(b"10000000\n".to_vec()), "{profile:?}");
    }
}

/// Allocation past the live limit ends in the out-of-memory trap.
#[test]
fn allocation_past_the_live_limit_is_the_out_of_memory_trap() {
    let src = "module Main exposing (main)\n\n\ngrow : String -> Int -> String\ngrow s n =\n    \
               if n == 0 then\n        s\n\n    else\n        grow (s ++ s) (n - 1)\n\n\n\
               main : String\nmain =\n    if grow \"ab\" 40 == \"\" then\n        \"empty\"\n\n    \
               else\n        \"full\"\n";
    let outcome = binary_of(src, "grow", Profile::Normal, &[]).expect("a trap");
    assert_eq!(outcome.trap, Some(Trap::OutOfMemory));
}

/// Keep 24 bytes of payload per element live across two walks. Three unboxed
/// integers occupy as much space as an integer and the old cell's two words.
fn a_list_of(n: u64) -> String {
    format!(
        "module Main exposing (main)\n\n\nmain : String\nmain =\n    \
         let\n        xs =\n            List.map (\\i -> (i, i, i)) (List.range 1 {n})\n    in\n    \
         String.fromInt (List.length xs + List.foldl (\\(x, y, z) m -> min m (min x (min y z))) 0 xs)\n"
    )
}

/// Program `src`'s binary under `profile`, built in `target/nuni-run/<stem>/`.
fn binary_at(src: &str, stem: &str, profile: Profile) -> PathBuf {
    binary(&c_of(src, &[]), &build_dir(stem), profile).expect("compiles")
}

/// How a run of `binary` by `sh` script `script` (`"$0"` is the binary), with `memory` as
/// `NUNI_MEMORY` if given, ended: its exit code, stdout and stderr.
fn run_with(binary: &Path, script: &str, memory: Option<&str>) -> (Option<i32>, String, String) {
    let mut command = std::process::Command::new("sh");
    command.args(["-c", script]).arg(binary).env_remove("NUNI_MEMORY");
    if let Some(memory) = memory {
        command.env("NUNI_MEMORY", memory);
    }
    ended(toolchain::output_within(&mut command, Duration::from_secs(60)).expect("runs"))
}

/// How a run that gave `out` ended: its exit code, stdout and stderr.
fn ended(out: std::process::Output) -> (Option<i32>, String, String) {
    let text = |b: Vec<u8>| String::from_utf8(b).expect("UTF-8");
    (out.status.code(), text(out.stdout), text(out.stderr))
}

const RUN: &str = "exec \"$0\"";

const HELLO: &str = "module Main exposing (main)\n\n\nmain : String\nmain =\n    \"hi\"\n";

const OUT_OF_MEMORY: (Option<i32>, &str, &str) = (Some(21), "", "nuni: trap out-of-memory\n");

/// `NUNI_MEMORY` sets the program's memory: live data may fill three quarters of it, so 64
/// MiB hold a million triples and trap at three million, with and without the
/// sanitizers.
#[test]
fn live_data_may_fill_three_quarters_of_nuni_memory() {
    for (profile, stem) in [(Profile::Normal, "memory"), (Profile::Sanitize, "memory-san")] {
        let fits = binary_at(&a_list_of(1_000_000), &format!("{stem}-fits"), profile);
        assert_eq!(
            run_with(&fits, RUN, Some("64M")),
            (Some(0), "1000000\n".into(), String::new()),
            "{profile:?}"
        );
        let past = binary_at(&a_list_of(3_000_000), &format!("{stem}-past"), profile);
        let past = run_with(&past, RUN, Some("64M"));
        let (code, out, err) = OUT_OF_MEMORY;
        assert_eq!(past, (code, out.into(), err.into()), "{profile:?}");
    }
}

/// Live data is counted as the C library holds it, its bookkeeping included, so a program
/// that fills its share stays inside its memory: a list growing without end under 256 MiB
/// stops out of memory with a peak resident set of at most seven eighths of that.
#[test]
fn a_program_out_of_memory_stays_inside_its_memory() {
    let binary = binary_at(&a_list_of(1_000_000_000_000), "endless-memory", Profile::Normal);
    let (out, peak) = run_with_peak(std::process::Command::new(binary).env("NUNI_MEMORY", "256M"));
    let (code, stdout, stderr) = OUT_OF_MEMORY;
    assert_eq!(ended(out), (code, stdout.into(), stderr.into()));
    assert!(peak > 0 && peak <= 224 << 10, "peak {peak} KiB");
}

/// Without `NUNI_MEMORY`, the memory is the machine's: under the suite's 6 GiB cap (or a
/// larger machine) over a GiB of live list runs.
#[test]
fn without_nuni_memory_a_program_may_use_the_machines_memory() {
    let n = 45_000_000;
    let ran = run_with(&binary_at(&a_list_of(n), "machine-memory", Profile::Normal), RUN, None);
    assert_eq!(ran, (Some(0), format!("{n}\n"), String::new()));
}

/// Given 6 GiB, a program's stack (an eighth, 768 MiB) holds a non-tail recursion over ten
/// million elements.
#[test]
fn an_eighth_of_six_gib_of_stack_holds_ten_million_frames() {
    let src = "module Main exposing (main)\n\n\nsum : List Int -> Int\nsum xs =\n    \
               case xs of\n        [] ->\n            0\n\n        x :: rest ->\n            \
               x + sum rest\n\n\nmain : String\nmain =\n    \
               String.fromInt (sum (List.range 1 10000000))\n";
    let ran = run_with(&binary_at(src, "deep-sum", Profile::Normal), RUN, Some("6G"));
    assert_eq!(ran, (Some(0), "50000005000000\n".into(), String::new()));
}

/// An address-space limit is the program's memory: under a 1 GB `ulimit -v` hello world runs,
/// and under 8 MB, whose eighth is no 1 MiB stack, the program stops out of memory before it
/// runs, never aborting. Told of more memory than the limit allows, the stack halves until it
/// is granted, or, under 6 MB, which the loaded program nearly fills, stops the same way.
#[test]
fn an_address_space_limit_shrinks_the_stack_or_stops_the_program() {
    let hello = binary_at(HELLO, "hello-ulimit", Profile::Normal);
    let under = |kib: u32, memory| run_with(&hello, &format!("ulimit -v {kib} && {RUN}"), memory);
    let (code, out, err) = OUT_OF_MEMORY;
    let out_of_memory = (code, out.to_owned(), err.to_owned());
    let ran = (Some(0), "hi\n".to_owned(), String::new());
    assert_eq!(under(1_000_000, None), ran);
    assert_eq!(under(100_000, Some("8G")), ran);
    assert_eq!(under(8_000, None), out_of_memory);
    assert_eq!(under(6_000, Some("8G")), out_of_memory);
}

/// A malformed `NUNI_MEMORY` stops the program before it runs: one line, exit 2. An empty one
/// is unset.
#[test]
fn a_malformed_nuni_memory_is_exit_2() {
    let hello = binary_at(HELLO, "hello-memory", Profile::Normal);
    assert_eq!(run_with(&hello, RUN, Some("")), (Some(0), "hi\n".into(), String::new()));
    for (memory, why) in [
        ("12x", "not a size (bytes, or a count of K, M or G)"),
        ("G", "not a size (bytes, or a count of K, M or G)"),
        ("-1", "not a size (bytes, or a count of K, M or G)"),
        ("0K", "zero"),
        ("99999999999999999999", "too large"),
        ("17179869184G", "too large"),
    ] {
        let ran = run_with(&hello, RUN, Some(memory));
        assert_eq!(
            ran,
            (Some(2), String::new(), format!("nuni: NUNI_MEMORY: {why}\n")),
            "{memory:?}"
        );
    }
}

/// A fault outside the guard region (a null write) and undefined behavior under the
/// sanitizers are failures, never outcomes.
#[test]
fn a_null_write_and_undefined_behavior_fail_the_harness() {
    let hello = "module Main exposing (main)\n\n\nmain : String\nmain =\n    \"hi\"\n";
    let ok = binary_of(hello, "hello-ok", Profile::Sanitize, &[]);
    assert_eq!(ok.map(|o| render(&o)), Ok(b"hi\n".to_vec()));
    let null = binary_of(hello, "hello-null", Profile::Normal, &["NUNI_TEST_NULL_WRITE"]);
    assert!(null.as_ref().is_err_and(|e| e.contains("SIGSEGV")), "{null:?}");
    let ub = binary_of(hello, "hello-ub", Profile::Sanitize, &["NUNI_TEST_UB"]);
    assert!(ub.is_err(), "{ub:?}");
}

/// `build` judges and roots the program in the project's root package wherever it is listed:
/// here last, after its dependencies.
#[test]
fn the_root_package_need_not_come_first() {
    let rooted_last = |src: &str| {
        let mut project = load::file(src.as_bytes().to_vec());
        let n = project.packages.len();
        assert_eq!(project.root, 0, "the loader lists the application first");
        project.packages.rotate_left(1);
        for package in &mut project.packages {
            package.direct_deps.iter_mut().for_each(|d| *d = (*d + n - 1) % n);
        }
        project.root = n - 1;
        build(&project, Roots::Main)
    };
    let hello = rooted_last("module Main exposing (main)\n\n\nmain : String\nmain =\n    \"hi\"\n");
    let stages = hello.stages.as_ref().expect("accepted");
    checked(stages).expect("checked");
    let agreement = differential(stages, &build_dir("rooted-last"), &[Profile::Normal]);
    assert_eq!(agreement, Ok(Agreement::Agree(b"hi\n".to_vec())));
    let broken = rooted_last("module Main exposing (main)\n\n\nmain : String\nmain =\n    1\n");
    assert!(broken.stages.is_none(), "a rejected root package builds nothing");
}

/// The adversarial programs agree in eval and their binary.
#[test]
fn the_adversarial_programs_agree() {
    adversarial_programs_agree(Profile::Normal);
}

/// The adversarial programs agree in their sanitized binary too: run at a milestone's close
/// (`--ignored`), as the `++` chain's sanitized build takes about a minute.
#[test]
#[ignore]
fn the_adversarial_programs_agree_sanitized() {
    adversarial_programs_agree(Profile::Sanitize);
}

fn adversarial_programs_agree(profile: Profile) {
    for (kind, n) in nuni_suite::backend::ADVERSARIAL {
        let (src, want) = kind.program(n);
        let build = built(&src);
        let stages = build.stages.as_ref().expect("accepted");
        checked(stages).unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
        let dir = build_dir(&format!("adversarial-{kind:?}"));
        let agreement = differential(stages, &dir, &[profile]);
        assert_eq!(agreement, Ok(Agreement::Agree(want)), "{kind:?}");
    }
}

/// Measures gcc on adversarial program `$KIND` (`List`, `If` or `Append`) of size `$N` (B1
/// Risks). Run by hand.
#[test]
#[ignore]
fn measure_gcc_on_an_adversarial_program() {
    use nuni_suite::backend::Adversarial;
    let n: usize = std::env::var("N").map_or(100_000, |n| n.parse().expect("N"));
    let kind = match std::env::var("KIND").as_deref() {
        Ok("If") => Adversarial::If,
        Ok("Append") => Adversarial::Append,
        _ => Adversarial::List,
    };
    let build = built(&kind.program(n).0);
    low(&build).expect("reaches C");
    let c = build.c().expect("checked to C");
    let started = std::time::Instant::now();
    let outcome = compiled(c, &build_dir("adversarial"), Profile::Normal);
    eprintln!(
        "{kind:?} N={n}: C {} bytes, gcc -O2 and the run {:.1} s",
        c.len(),
        started.elapsed().as_secs_f64()
    );
    let out = outcome.map(|o| render(&o));
    eprintln!("{:?}", out.map(|o| String::from_utf8_lossy(&o[..o.len().min(40)]).into_owned()));
}

/// A `Float`'s text agrees in every run, the runtime's C with the interpreters' Rust, and reads
/// back (eval.float.format): for every power of two and its neighbours (where the shortest
/// digits are hardest to find) and 20,000 seeded bit patterns, the text the interpreters write
/// reads back to a value whose text in each run is that text, and
/// `toFloat (fromFloat x) == Just x`; with a `+` in its exponent ([`signed`]), it reads back to
/// the same value. The program prints each text that fails, then the count.
#[test]
fn a_floats_text_reads_back_and_agrees_in_every_run() {
    let mut bits: Vec<u64> = (0..52).map(|k| 1u64 << k).collect();
    bits.extend((1..2047u64).map(|e| e << 52));
    let neighbours: Vec<u64> = bits.iter().flat_map(|&b| [b - 1, b + 1]).collect();
    bits.extend(neighbours);
    let mut rng = nuni_base::rng::SplitMix64::new(0xF10A7);
    bits.extend((0..20_000).map(|_| rng.next_u64()));
    let mut values: Vec<f64> = bits.into_iter().map(f64::from_bits).collect();
    values.retain(|x| !x.is_nan());
    values.extend([-0.0, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN]);
    let texts: Vec<String> = values.into_iter().map(nuni_core::float::to_text).collect();
    let quoted: Vec<String> = texts.iter().map(|t| format!("\"{t}\"")).collect();
    let pairs: Vec<String> =
        texts.iter().filter_map(|t| Some(format!("( \"{t}\", \"{}\" )", signed(t)?))).collect();
    let src = format!(
        "module Main exposing (main)\n\n\ncheck : String -> String\ncheck text =\n    \
         case String.toFloat text of\n        Just x ->\n            \
         if String.fromFloat x == text && String.toFloat (String.fromFloat x) == Just x then\n                \
         \"\"\n\n            else\n                text ++ \" \"\n\n        \
         Nothing ->\n            text ++ \"? \"\n\n\nplus : ( String, String ) -> String\n\
         plus ( text, variant ) =\n    if String.toFloat variant == String.toFloat text then\n        \
         \"\"\n\n    else\n        variant ++ \"+ \"\n\n\nmain : String\nmain =\n    \
         String.concat (List.map check texts) ++ String.concat (List.map plus signed)\n        \
         ++ String.fromInt (List.length texts)\n\n\n\
         texts : List String\ntexts =\n    [ {}\n    ]\n\n\n\
         signed : List ( String, String )\nsigned =\n    [ {}\n    ]\n",
        quoted.join("\n    , "),
        pairs.join("\n    , ")
    );
    let build = built(&src);
    let stages = build.stages.as_ref().expect("accepted");
    low(&build).expect("reaches C");
    let want = format!("{}\n", texts.len()).into_bytes();
    let profiles = [Profile::Normal, Profile::Sanitize];
    let got = differential(stages, &build_dir("float_text"), &profiles);
    assert_eq!(got, Ok(Agreement::Agree(want)));
}

/// Another spelling of `text`, a `Float`'s: its exponent's `+` left out, or `E+0` added; none for
/// a negative exponent and the infinities.
fn signed(text: &str) -> Option<String> {
    match text.split_once('e') {
        Some((m, e)) => e.strip_prefix('+').map(|e| format!("{m}E{e}")),
        None => text.ends_with(|c: char| c.is_ascii_digit()).then(|| format!("{text}E+0")),
    }
}

const TWICE: &str = "module Main exposing (main)\n\n\nmain : String\nmain =\n    let\n        s =\n            String.fromInt 42\n    in\n    String.fromInt (String.length (s ++ s))\n";

/// Final Low of `build` with its first `dup` or `drop` (as `count` picks) taken out.
fn without(build: &Build, count: fn(&Stmt) -> bool) -> Low {
    let mut low = low(build).expect("reaches C").clone();
    let f = low.funcs.iter_mut().find(|f| f.stmts.iter().any(count)).expect("a count to remove");
    let k = f.stmts.iter().position(count).expect("found");
    f.stmts.remove(k);
    let b = f.blocks.iter_mut().find(|b| b.stmts.as_usize().contains(&k)).expect("its block");
    b.stmts.len -= 1;
    for b in f.blocks.iter_mut().filter(|b| b.stmts.start as usize > k) {
        b.stmts.start -= 1;
    }
    low
}

/// A fold frees the list it walks when its caller has no more use for it, and only then: here
/// one list is fresh, one is held by another value too, and one is a program's own.
#[test]
fn a_fold_frees_only_a_list_no_one_else_holds() {
    let src = "module Main exposing (main)\n\n\ntotal : List Int -> Int -> Int\ntotal xs acc =\n    \
               case xs of\n        [] ->\n            acc\n\n        x :: rest ->\n            \
               total rest (acc * 3 + x)\n\n\npick : Int -> List (List Int) -> List Int\n\
               pick n rows =\n    case rows of\n        [] ->\n            fixed\n\n        \
               row :: rest ->\n            if n == 0 then\n                row\n\n            \
               else\n                pick (n - 1) rest\n\n\nbuild : Int -> List Int\nbuild n =\n    \
               if n == 0 then\n        []\n\n    else\n        n :: build (n - 1)\n\n\n\
               fixed : List Int\nfixed =\n    build 3\n\n\nmain : String\nmain =\n    let\n        \
               rows =\n            [ build 4, build 5 ]\n    in\n    [ total (build 6) 0\n    \
               , total (pick 1 rows) 0\n    , total (pick 1 rows) 1\n    , total (pick 9 rows) 0\n    \
               , total fixed 1\n    ]\n        |> List.map String.fromInt\n        |> String.join \" \"\n";
    let build = built(src);
    let stages = build.stages.as_ref().expect("accepted");
    let ran = differential(stages, &build_dir("fold-frees"), &[Profile::Normal, Profile::Sanitize]);
    assert_eq!(ran, Ok(Agreement::Agree(b"2005 547 790 34 61\n".to_vec())));
    // A scalar-only block can be freed in one step. A block of strings gives
    // the consuming copy work to do as it passes each element.
    let strings = src
        .replace("List Int", "List String")
        .replace("3 + x", "3 + String.length x")
        .replace("n :: build", "String.repeat n \"x\" :: build");
    let build = built(&strings);
    let stages = build.stages.as_ref().expect("accepted");
    let ran =
        differential(stages, &build_dir("fold-strings"), &[Profile::Normal, Profile::Sanitize]);
    assert_eq!(ran, Ok(Agreement::Agree(b"2005 547 790 34 61\n".to_vec())));
    let low = low(&build).expect("reaches C");
    let asks = |f: &Func| f.stmts.iter().any(|s| matches!(s, Stmt::Let { op: Op::Sole(_), .. }));
    assert!(low.funcs.iter().any(asks), "a function that chooses");
}

/// The counts are live: a `drop` taken out leaves an object at the end, in the Low interpreter
/// and the sanitized binary (B-I7); a `dup` taken out frees an object still in use, which the
/// Low interpreter catches. The ownership checker (B-I6) rejects both.
#[test]
fn a_missing_drop_or_dup_is_caught() {
    let build = built(TWICE);
    let stages = build.stages.as_ref().expect("accepted");
    assert_eq!(
        differential(stages, &build_dir("twice"), &[Profile::Sanitize]),
        Ok(Agreement::Agree(b"4\n".to_vec()))
    );
    let leaky = without(&build, |s| matches!(s, Stmt::Drop(_)));
    let owned = |low: &Low| nuni_low::check_ownership(low).map_err(|e| e[0].message.clone());
    let leak = owned(&leaky);
    assert!(leak.as_ref().is_err_and(|e| e.contains("still owns a reference")), "{leak:?}");
    let trap = nuni_low::eval(&leaky).trap;
    let left = "Low eval: 1 objects live at the end (B-I7)";
    assert_eq!(trap, Some(Trap::Internal(left.into())), "the string joined");
    let c = nuni_c::c(&leaky, &build.result.interner);
    let run = compiled(&c, &build_dir("twice-leaky"), Profile::Sanitize);
    assert!(run.as_ref().is_err_and(|e| e.contains("1 objects live at exit")), "{run:?}");
    let short = without(&build, |s| matches!(s, Stmt::Dup(_)));
    let missing = owned(&short);
    assert!(missing.as_ref().is_err_and(|e| e.contains("without a reference")), "{missing:?}");
    let trap = nuni_low::eval(&short).trap;
    assert!(
        matches!(&trap, Some(Trap::Internal(why)) if why.contains("of freed object")),
        "{trap:?}"
    );
}

/// The peak resident set of running process `pid` so far, in KiB (`VmHWM`), if it still runs.
fn peak_kib(pid: u32) -> Option<u64> {
    // Until it runs its program, a new process has the memory of this one.
    if std::fs::read_link(format!("/proc/{pid}/exe")).ok()? == std::env::current_exe().ok()? {
        return None;
    }
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status.lines().find_map(|l| l.strip_prefix("VmHWM:"))?;
    line.trim().strip_suffix("kB")?.trim().parse().ok()
}

/// How `command` ended, run for at most 120 s, and its peak resident set in KiB: the kernel's,
/// polled as it runs.
fn run_with_peak(command: &mut std::process::Command) -> (std::process::Output, u64) {
    let started = std::time::Instant::now();
    let mut child = command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("runs");
    let mut peak = 0;
    while child.try_wait().expect("waits").is_none() {
        assert!(started.elapsed().as_secs() < 120, "over 120 s");
        peak = peak.max(peak_kib(child.id()).unwrap_or(0));
        std::thread::sleep(Duration::from_millis(10));
    }
    (child.wait_with_output().expect("its output"), peak)
}

/// A program allocating about 18 GiB over its life, its live set under 1 MiB, runs in a
/// resident set under 100 MiB: each round doubles two strings 14 times (from a number's text
/// and from `"x"`) and sums their lengths through a list, so every string but the last of
/// each doubling, and the list, must be freed. The peak is the kernel's, polled as it runs.
#[test]
fn a_program_allocating_far_more_than_it_keeps_runs_in_bounded_memory() {
    const ROUNDS: u64 = 100_000;
    let src = "module Main exposing (main)\n\n\ngrow : String -> Int -> String\ngrow s n =\n    \
               if n == 0 then\n        s\n\n    else\n        grow (s ++ s) (n - 1)\n\n\n\
               round : Int -> Int\nround k =\n    List.foldl (\\s total -> total + String.length s) 0 \
               [ grow (String.fromInt k) 14, grow \"x\" 14 ]\n\n\nloop : Int -> Int -> Int\nloop k total =\n    \
               if k == 0 then\n        total\n\n    else\n        loop (k - 1) (total + round k)\n\n\n\
               main : String\nmain =\n    String.fromInt (loop ROUNDS 0)\n"
        .replace("ROUNDS", &ROUNDS.to_string());
    // A round starting from `d` characters makes strings of `d * 2^i` bytes for i in 1..=14.
    let starts: u64 = (1..=ROUNDS).map(|k| k.to_string().len() as u64 + 1).sum();
    let allocated = starts * ((1 << 15) - 2);
    assert!(allocated >= 16 << 30, "{allocated} bytes");
    let build = built(&src);
    let dir = build_dir("bounded");
    std::fs::create_dir_all(&dir).expect("a build directory");
    let binary = dir.join("normal");
    let c = build.c().expect("reaches C");
    toolchain::compile(c, &dir.join("normal.c"), &binary, Profile::Normal).expect("compiles");
    let started = std::time::Instant::now();
    let (out, peak) = run_with_peak(&mut std::process::Command::new(&binary));
    eprintln!(
        "bounded: {:.1} GiB allocated, peak {peak} KiB, {:.1} s",
        allocated as f64 / f64::from(1 << 30),
        started.elapsed().as_secs_f64()
    );
    assert_eq!(out.stdout, format!("{}\n", starts << 14).into_bytes());
    assert!(peak > 0 && peak < 100 << 10, "peak {peak} KiB");
}

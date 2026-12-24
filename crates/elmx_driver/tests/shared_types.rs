//! Imported ground types are shared by every use in a module (M4 CP5, plan "Shared nodes"):
//! a use that fails against one must not change it, so a later definition still reports its
//! own error, and a definition that uses it correctly keeps a type with no poison.
use elmx_driver::{ModuleSource, Options, Package, Project, Retain, Verdict, check};

fn project(modules: &[(&str, &str)]) -> Project {
    let modules = modules
        .iter()
        .map(|(name, body)| ModuleSource {
            name: (*name).into(),
            bytes: body.as_bytes().to_vec(),
            in_source_dir: true,
        })
        .collect();
    Project {
        packages: vec![Package { name: "app".into(), modules, ..Package::default() }],
        root: 0,
    }
}

/// Main's definition types, as printed, and its Types error count.
fn main_types(p: &Project) -> (Vec<String>, usize) {
    let options = Options { retain: Retain::TypedIr, ..Options::default() };
    let r = elmx_base::on_big_stack({
        let p = p.clone();
        move || check(&p, &options)
    });
    let m = r.modules.iter().find(|m| m.name == "Main").expect("Main");
    assert_eq!(m.verdict, Verdict::Reject(elmx_base::Phase::Types), "{:?}", m.diagnostics);
    let errors = m.diagnostics.iter().filter(|d| d.phase == elmx_base::Phase::Types).count();
    let t = m.typed.as_ref().expect("typed");
    let types = t
        .hir
        .defs
        .iter_enumerated()
        .map(|(i, d)| {
            let ty = elmx_ir::display_type(&t.types, t.def_scheme[i].ty, &r.interner);
            format!("{} : {ty}", r.interner.resolve(d.name))
        })
        .collect();
    (types, errors)
}

const LIB: &str = "module Lib exposing (..)\n\n\ntype U\n    = U\n\n\ntype V\n    = V\n\n\nf : U -> U\nf u =\n    u\n\n\na : { x : U }\na =\n    { x = U }\n";

#[test]
fn a_misused_imported_ground_function_stays_intact() {
    let main = "module Main exposing (..)\n\nimport Lib exposing (..)\n\n\nbad =\n    f V\n\n\ngood =\n    f U\n\n\nplanted =\n    f (f V)\n";
    let (types, errors) = main_types(&project(&[("Lib", LIB), ("Main", main)]));
    assert_eq!(errors, 2, "{types:?}");
    assert_eq!(types[1], "good : U", "{types:?}");
}

#[test]
fn two_imported_ground_types_mismatching_below_the_top_stay_intact() {
    let other = "module Other exposing (..)\n\nimport Lib exposing (..)\n\n\nb : { x : V }\nb =\n    { x = V }\n";
    let main = "module Main exposing (..)\n\nimport Lib exposing (..)\nimport Other exposing (..)\n\n\nboth =\n    [ a, b ]\n\n\nfirst =\n    a.x\n\n\nplanted =\n    [ a, b ]\n";
    let (types, errors) = main_types(&project(&[("Lib", LIB), ("Other", other), ("Main", main)]));
    assert_eq!(errors, 2, "{types:?}");
    assert_eq!(types[1], "first : U", "{types:?}");
}

// regress: M4-CP5-R1-B3
#[test]
fn a_failure_between_two_ground_types_is_reported_once() {
    // The list's element type is the first entry's (shared, ground) record; the second entry
    // fails against it, and the use's own element node becomes the poison type, so the third
    // entry adds nothing (I6; review M4 CP5 B3).
    let other = "module Other exposing (..)\n\nimport Lib exposing (..)\n\n\nb : { x : V }\nb =\n    { x = V }\n";
    let main = "module Main exposing (..)\n\nimport Lib exposing (..)\nimport Other exposing (..)\n\n\nboth =\n    [ a, b, b ]\n";
    let (_, errors) = main_types(&project(&[("Lib", LIB), ("Other", other), ("Main", main)]));
    assert_eq!(errors, 1);
}

// regress: M4-CP7-R1-N2
#[test]
fn a_private_variable_bound_to_a_ground_type_fails_once() {
    // `p` takes `a`'s (shared, ground) type; against `b`'s it fails, and `p`'s own class
    // becomes the poison type (not just the instance it met), so the third use adds nothing,
    // as in Elm (review M4 CP5 round 2 N2, CP7 N2).
    let other = "module Other exposing (..)\n\nimport Lib exposing (..)\n\n\nb : { x : V }\nb =\n    { x = V }\n";
    let main = "module Main exposing (..)\n\nimport Lib exposing (..)\nimport Other exposing (..)\n\n\nsame x y =\n    [ x, y ]\n\n\nt p =\n    ( same p a, same p b, same p b )\n";
    let (_, errors) = main_types(&project(&[("Lib", LIB), ("Other", other), ("Main", main)]));
    assert_eq!(errors, 1);
}

// regress: M4-CP5-R1-B1
#[test]
fn a_large_polymorphic_import_has_its_own_allowance() {
    // Each use copies the imported scheme's 3,000-field record: the per-use budget (plan I5;
    // review M4 CP5 B1). Elm compiles it.
    let fields: Vec<String> = (0..3000).map(|i| format!("f{i} : a")).collect();
    let lib = format!(
        "module Lib exposing (..)\n\n\nbig : {{ {} }} -> a\nbig r =\n    r.f0\n",
        fields.join(", ")
    );
    let uses: String = (0..20).map(|k| format!("\n\nu{k} =\n    Lib.big\n")).collect();
    let main = format!("module Main exposing (..)\n\nimport Lib\n{uses}");
    let p = project(&[("Lib", &lib), ("Main", &main)]);
    let r = elmx_base::on_big_stack(move || check(&p, &Options::default()));
    let m = r.modules.iter().find(|m| m.name == "Main").expect("Main");
    assert_eq!(m.verdict, Verdict::Accept, "{:?}", m.diagnostics);
}

// regress: M4-CP5-R1-B2, M4-CP5-R2-B2
#[test]
fn an_effect_map_that_is_not_polymorphic_is_a_types_error() {
    // `cmdMap` must work for any `a` and `b` (Elm's `checkMap` makes them rigid; on this
    // module Elm stops with "You ran into a compiler bug"; review M4 CP5 B2).
    let fx = |map: &str| {
        format!(
            "effect module Fx where {{ command = MyCmd }} exposing (..)\n\nimport Elm.Kernel.Fx\nimport Platform\nimport Basics exposing (Never, Int)\nimport Platform.Cmd exposing (Cmd)\n\n\ntype MyCmd msg\n    = Send msg\n\n\ntype alias State =\n    ()\n\n\ninit : Platform.Task Never State\ninit =\n    Elm.Kernel.Fx.init\n\n\nonEffects : Platform.Router msg Never -> List (MyCmd msg) -> State -> Platform.Task Never State\nonEffects router cmds state =\n    Elm.Kernel.Fx.onEffects\n\n\nonSelfMsg : Platform.Router msg Never -> Never -> State -> Platform.Task Never State\nonSelfMsg router self state =\n    Elm.Kernel.Fx.onSelfMsg\n\n\n{map}\ncmdMap f (Send a) =\n    Send (f a)\n"
        )
    };
    let core = "module Platform exposing (..)\n\n\ntype Task x a\n    = Task\n\n\ntype Router a b\n    = Router\n";
    let basics =
        "module Basics exposing (..)\n\n\ntype Never\n    = Never Never\n\n\ntype Int\n    = Int\n";
    let cmd = "module Platform.Cmd exposing (..)\n\n\ntype Cmd msg\n    = Cmd\n";
    let verdict = |map: &str| {
        let modules =
            [("Platform", core), ("Basics", basics), ("Platform.Cmd", cmd), ("Fx", &fx(map))]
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
        let m = r.modules.iter().find(|m| m.name == "Fx").expect("Fx");
        (m.verdict, m.diagnostics.clone())
    };
    let (v, d) = verdict("cmdMap : (a -> b) -> MyCmd a -> MyCmd b");
    assert_eq!(v, Verdict::Accept, "{d:?}");
    // `a` and `b` may meet: Elm accepts this one.
    let (v, d) = verdict("cmdMap : (a -> a) -> MyCmd a -> MyCmd a");
    assert_eq!(v, Verdict::Accept, "{d:?}");
    // A variable reached through a record's field keeps `a` and `b` generic: the walk reads
    // the fields of a record that has variables in them (as today; Elm crashes on any map
    // whose `a` is not its own).
    let (v, d) = verdict("cmdMap : ({ f : a } -> { f : b }) -> MyCmd { f : a } -> MyCmd { f : b }");
    assert_eq!(v, Verdict::Accept, "{d:?}");
    let (v, d) = verdict("cmdMap : (Int -> Int) -> MyCmd Int -> MyCmd Int");
    assert_eq!(v, Verdict::Reject(elmx_base::Phase::Types), "{d:?}");
    assert!(d.iter().any(|d| d.code == elmx_base::codes::EFFECT_MAP_NOT_POLYMORPHIC), "{d:?}");
    // A shared (DAG) type of 2^40 nodes as a tree: the check stays linear (review M4 CP5 B4).
    let aliases: String = (1..=40)
        .map(|k| format!("type alias T{k} =\n    ( T{}, T{} )\n\n\n", k - 1, k - 1))
        .collect();
    let (v, d) = verdict(&format!(
        "type alias T0 =\n    Int\n\n\n{aliases}cmdMap : (T40 -> T40) -> MyCmd T40 -> MyCmd T40"
    ));
    assert_eq!(v, Verdict::Reject(elmx_base::Phase::Types), "{d:?}");
    assert!(d.iter().any(|d| d.code == elmx_base::codes::EFFECT_MAP_NOT_POLYMORPHIC), "{d:?}");
}

#[test]
fn a_dag_of_shared_tuples_is_accepted_at_twenty_levels() {
    // `x_k = ( x_(k-1), x_(k-1) )` from a ground `x_0`: each definition's type has no
    // variable, so generalization makes it ground and every use shares it (plan I5: Accept,
    // no Limit). At top level and in a `let`.
    let tuples: String =
        (1..=20).map(|k| format!("\n\nx{k} =\n    ( x{}, x{} )\n", k - 1, k - 1)).collect();
    let top =
        format!("module Main exposing (..)\n\nimport Lib exposing (..)\n\n\nx0 =\n    U\n{tuples}");
    let lets: String = (1..=20)
        .map(|k| format!("        x{k} =\n            ( x{}, x{} )\n\n", k - 1, k - 1))
        .collect();
    let inner = format!(
        "module Main exposing (..)\n\nimport Lib exposing (..)\n\n\nm =\n    let\n        x0 =\n            U\n\n{lets}    in\n    x20\n"
    );
    for main in [top, inner] {
        let p = project(&[("Lib", LIB), ("Main", &main)]);
        let r = elmx_base::on_big_stack(move || check(&p, &Options::default()));
        let m = r.modules.iter().find(|m| m.name == "Main").expect("Main");
        assert_eq!(m.verdict, Verdict::Accept, "{:?}", m.diagnostics);
    }
}

// regress: M4-CP8-R3-B1
#[test]
fn a_failed_pair_does_not_poison_a_later_use() {
    // `xs`'s list meets a tuple and fails; `slen xs` is still its own error, as in Elm (CP8
    // review round 3: poisoning every failed pair's merged root silenced it). Only a node that
    // closes a cycle is poisoned.
    let main = "module Main exposing (..)\n\nimport Lib exposing (..)\n\n\nlen : List a -> U\nlen _ =\n    U\n\n\nslen : U -> U\nslen u =\n    u\n\n\nsame : a -> a -> a\nsame x _ =\n    x\n\n\nf xs u =\n    ( len xs, same ( ( u, u ), u ) ( xs, U ), slen xs )\n";
    let (_, errors) = main_types(&project(&[("Lib", LIB), ("Main", main)]));
    assert_eq!(errors, 2);
}

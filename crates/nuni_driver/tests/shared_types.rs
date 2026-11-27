//! Imported ground types are shared by every use in a module (M4 CP5, plan "Shared nodes"):
//! a use that fails against one must not change it, so a later definition still reports its
//! own error, and a definition that uses it correctly keeps a type with no poison.
use nuni_driver::{ModuleSource, Options, Package, Project, Retain, Verdict, check};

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
    let r = nuni_base::on_big_stack({
        let p = p.clone();
        move || check(&p, &options)
    });
    let m = r.modules.iter().find(|m| m.name == "Main").expect("Main");
    assert_eq!(m.verdict, Verdict::Reject(nuni_base::Phase::Types), "{:?}", m.diagnostics);
    let errors = m.diagnostics.iter().filter(|d| d.phase == nuni_base::Phase::Types).count();
    let t = m.typed.as_ref().expect("typed");
    let types = t
        .hir
        .defs
        .iter_enumerated()
        .map(|(i, d)| {
            let ty = nuni_ir::display_type(&t.types, t.def_scheme[i].ty, &r.interner);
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

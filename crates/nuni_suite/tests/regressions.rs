//! Re-plant tests through nuni's public interface (plan E1): each checks a one-module
//! application, over the vendored prelude, with `nuni_driver::check`, and pins what a past bug
//! changed in the output. They replace tests that reached the bug through internal APIs, which
//! the elegance milestones rework (`tests/replant/*.patch` name them).

use nuni_base::{DiagKind, Diagnostic, Phase};
use nuni_driver::{Options, ProjectResult, Verdict, check};

/// The check of a one-module application, and `Main`'s index in its modules.
fn checked(src: Vec<u8>) -> (ProjectResult, usize) {
    let prelude = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
    let project = nuni_suite::load::load_file(src, &prelude).expect("loads");
    let result = check(&project, &Options::default());
    let main = result.modules.iter().position(|m| m.package == project.root).expect("Main");
    (result, main)
}

/// `Main`'s verdict and diagnostics.
fn main(src: &str) -> (Verdict, Vec<Diagnostic>) {
    let (result, main) = checked(src.as_bytes().to_vec());
    let m = &result.modules[main];
    (m.verdict, m.diagnostics.clone())
}

fn phases(diags: &[Diagnostic]) -> Vec<Phase> {
    diags.iter().map(|d| d.phase).collect()
}

// regress: M5-CP2-R1-B1
#[test]
fn a_broken_item_declared_first_does_not_take_a_clean_items_names() {
    // A broken union declares `C` and `T`, which clean declarations after it declare too: the
    // clean ones own the names, with no clash, so `z` and `w` keep their type errors.
    let src = "module Main exposing (..)\n\n\ntype T\n    = A\n    | C (\n\n\ntype U\n    = C\n    | D\n\n\ntype alias T =\n    U\n\n\nz : ()\nz =\n    C\n\n\nw : T\nw =\n    ()\n";
    let (verdict, diags) = main(src);
    assert_eq!(verdict, Verdict::Reject(Phase::Syntax));
    assert_eq!(phases(&diags), [Phase::Syntax, Phase::Types, Phase::Types], "{diags:?}");
}

// regress: M5-CP3-F1 and its relevance bit (M5-CP3-F1-bit)
#[test]
fn deep_patterns_in_a_tuple_and_a_list_are_checked_within_the_budget() {
    // finos/morphir-elm `Morphir.IR.SDK.Maybe`, reduced: without row relevance the pattern
    // check multiplied the components' paths and spent its budget. The tuple needs demotion;
    // the list of four (the module's own shape) needs the relevance bit as well.
    let name = |s: &str| {
        format!("[ [ \"morphir\" ], [ \"s\", \"d\", \"k\" ] ], [ [ \"maybe\" ] ], [ \"{s}\" ]")
    };
    let just = |v: &str| format!("Apply () (Con () ( {} )) {v}", name("just"));
    let nothing = format!("Con () ( {} )", name("nothing"));
    let mut src = format!(
        "module Main exposing (..)\n\n\ntype V s\n    = Apply () (V s) (V s)\n    | Con () ( List (List s), List (List s), List s )\n    | Other\n\n\nf a b c =\n    case ( a, b, c ) of\n        ( {}, {}, {} ) ->\n            1\n\n        ( _, _, {nothing} ) ->\n            2\n\n        ( _, {nothing}, _ ) ->\n            3\n\n        ( {nothing}, _, _ ) ->\n            4\n\n        _ ->\n            5\n",
        just("x"),
        just("y"),
        just("z")
    );
    let row = |i: usize| {
        let cells: Vec<&str> =
            (0..4).map(|j| if j == i { nothing.as_str() } else { "_" }).collect();
        format!("        [ {} ] ->\n            {i}\n\n", cells.join(", "))
    };
    let firsts: Vec<String> = ["w", "x", "y", "z"].iter().map(|v| just(v)).collect();
    src += &format!(
        "\n\ng a b c d =\n    case [ a, b, c, d ] of\n        [ {} ] ->\n            9\n\n{}        _ ->\n            5\n",
        firsts.join(", "),
        (0..4).rev().map(row).collect::<String>()
    );
    let (verdict, diags) = main(&src);
    let limits: Vec<_> = diags.iter().filter(|d| d.kind == DiagKind::Limit).collect();
    assert!(limits.is_empty(), "{limits:?}");
    assert_eq!(verdict, Verdict::Accept, "{diags:?}");
}

// Not M5-CP2-R1-N4's test (that bug changes only a node's flag, which nothing outputs; its
// views test judges it): the recovery around the same input.
#[test]
fn an_indented_first_token_leaves_the_next_definition_checked() {
    // The leftovers of an indented first token are a broken item of their own: the definition
    // after it is clean, so its type error is still reported.
    let (verdict, diags) = main("  x\n\n\ny : String\ny =\n    1\n");
    assert_eq!(verdict, Verdict::Reject(Phase::Syntax));
    assert!(phases(&diags).contains(&Phase::Types), "{diags:?}");
}

// regress: M5-CP4-R1-B1
#[test]
fn a_broken_definition_keeps_its_annotations_name() {
    // `f : a -> b c` is broken; a token the parser skipped (`c`) must not name it, or `g`'s
    // use of `f` finds no definition.
    let (verdict, diags) = main("module Main exposing (..)\n\n\nf : a -> b c\n\n\ng =\n    f\n");
    assert_eq!(verdict, Verdict::Reject(Phase::Syntax));
    let names: Vec<_> = diags.iter().filter(|d| d.phase == Phase::Names).collect();
    assert!(names.is_empty(), "{names:?}");
}

// regress: E5 CP3 (the order the undeclared variables of an alias are listed in)
#[test]
fn an_aliass_undeclared_variables_are_listed_last_first() {
    // Canonicalization walks the alias's body from a stack, so `( a, b )` lists `b` first; the
    // E5 rewrite onto accessors keeps that order (plan E5, "Walk orders").
    let src = "module Main exposing (..)\n\n\ntype alias A =\n    ( a, b )\n";
    let (verdict, diags) = main(src);
    assert_eq!(verdict, Verdict::Reject(Phase::Names));
    let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "the type alias `A` must use exactly the type variables it declares (undeclared: `b`, `a`)"
        ]
    );
}

// regress: E1 CP4 review-log (a nameless declaration's placeholder name in the interface)
#[test]
fn a_nameless_declaration_leaves_only_no_name_unresolved() {
    // Bank mutant 1-232: `type type alias R` parses as a union with no name. Its interface
    // entry is named `NO_NAME`; every other name of the interface is a symbol of the session.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/bank/mutants/1-232/src/Main.nuni");
    let (result, main) = checked(std::fs::read(path).expect("the mutant"));
    let m = &result.modules[main];
    assert_eq!(m.verdict, Verdict::Reject(Phase::Syntax));
    let iface = &result.interfaces[m.id.0 as usize];
    // The item names (the canonical module name and the type table's symbols are resolved by
    // the self-snapshot's recorder, whose `name_of` panics on a stray one).
    let mut names: Vec<nuni_base::Symbol> = Vec::new();
    names.extend(iface.values.iter().map(|v| v.name));
    names.extend(iface.ctors.iter().map(|c| c.name));
    names.extend(iface.unions.iter().flat_map(|u| std::iter::once(u.name).chain(u.params.clone())));
    for a in &iface.aliases {
        names.push(a.name);
        names.extend(a.params.iter().chain(a.record_fields.iter().flatten()));
    }
    names.extend(iface.binops.iter().map(|b| b.name));
    names.extend(iface.by_name.iter().map(|&(s, _)| s));
    let interned = result.interner.len();
    let stray: Vec<_> = names
        .iter()
        .filter(|&&s| s != nuni_ir::NO_NAME && s.as_u32() as usize >= interned)
        .collect();
    assert!(stray.is_empty(), "names outside the interner: {stray:?}");
    assert!(names.contains(&nuni_ir::NO_NAME), "the nameless union is in the interface");
}

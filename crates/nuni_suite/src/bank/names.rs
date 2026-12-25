//! The `names` generator: modules `A` and `B` define `Int` values (and `A` a union `T`), and
//! `Main` imports them, `A` exposing all or some of its names, `B` under an alias or exposing
//! some, and uses them unqualified, qualified, through the alias, in `let`s, lambdas and a
//! `case` on `T`. About half the programs carry one planted error of Imports or Names: an
//! unknown name or type, an unknown or unexposed qualified name, an import exposing a name its
//! module lacks, an ambiguous unqualified name, a shadowed one, or a missing module.

use nuni_base::rng::SplitMix64;

use super::{Program, fresh};

/// The planted errors.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Plant {
    UnknownName,
    UnknownQualified,
    NotExposed,
    ExposingMissing,
    Ambiguous,
    Shadowing,
    MissingModule,
    UnknownType,
}

const PLANTS: [Plant; 8] = [
    Plant::UnknownName,
    Plant::UnknownQualified,
    Plant::NotExposed,
    Plant::ExposingMissing,
    Plant::Ambiguous,
    Plant::Shadowing,
    Plant::MissingModule,
    Plant::UnknownType,
];

/// A program; with `plant`, one planted error.
pub(super) fn program(rng: &mut SplitMix64, plant: bool) -> Program {
    let plant = plant.then(|| PLANTS[rng.below(PLANTS.len())]);
    let a: Vec<String> = (1..=2 + rng.below(4)).map(|k| format!("a{k}")).collect();
    let b: Vec<String> = (1..=2 + rng.below(4)).map(|k| format!("b{k}")).collect();
    let module = |name: &str, exposing: &str, values: &[String], extra: &str| {
        let mut text = format!("module {name} exposing ({exposing})\n{extra}");
        for (k, v) in
            values.iter().chain(["common".to_owned(), "hidden".to_owned()].iter()).enumerate()
        {
            text.push_str(&format!("\n\n{v} : Int\n{v} =\n    {k}\n"));
        }
        text
    };
    // `A` exposes its values, `common` and `T(..)`, never `hidden`; `B` exposes everything.
    let a_exposing = format!("{}, common, T(..)", a.join(", "));
    let a_text = module("A", &a_exposing, &a, "\n\ntype T\n    = T1\n    | T2\n");
    let b_text = module("B", "..", &b, "");

    // How `Main` imports them, and what it can then name unqualified.
    let ambiguous = plant == Some(Plant::Ambiguous);
    let mut unqualified: Vec<String> = Vec::new();
    let a_import = if ambiguous || rng.below(2) == 0 {
        unqualified.extend(a.iter().cloned());
        "import A exposing (..)".to_owned()
    } else {
        let some: Vec<String> = a.iter().filter(|_| rng.below(2) == 0).cloned().collect();
        unqualified.extend(some.iter().cloned());
        let mut list = some.clone();
        list.push("T(..)".into());
        if plant == Some(Plant::ExposingMissing) {
            list.push("nothere".into());
        }
        format!("import A exposing ({})", list.join(", "))
    };
    let (b_import, b_qual) = if ambiguous {
        unqualified.extend(b.iter().cloned());
        ("import B exposing (..)".to_owned(), "B")
    } else if rng.below(2) == 0 {
        ("import B as Bee".to_owned(), "Bee")
    } else {
        let one = b[rng.below(b.len())].clone();
        unqualified.push(one.clone());
        (format!("import B exposing ({one})"), "B")
    };
    let mut head = format!("module Main exposing (..)\n\n{a_import}\n{b_import}\n");
    if plant == Some(Plant::MissingModule) {
        head.push_str("import Missing\n");
    }

    // The references `Main`'s definitions can make, all of type `Int`.
    let mut refs: Vec<String> = unqualified;
    refs.extend(a.iter().map(|v| format!("A.{v}")));
    refs.extend(b.iter().map(|v| format!("{b_qual}.{v}")));
    refs.push("A.common".into());
    refs.push(format!("{b_qual}.common"));
    let mut names = 0;
    let mut defs: Vec<String> = Vec::new();
    let mut own: Vec<String> = Vec::new();
    let count = 3 + rng.below(4);
    // Which definition carries the planted error.
    let at = rng.below(count);
    for k in 0..count {
        let name = format!("m{k}");
        let mut terms: Vec<String> = (0..1 + rng.below(3))
            .map(|_| {
                let pool = if !own.is_empty() && rng.below(3) == 0 { &own } else { &refs };
                pool[rng.below(pool.len())].clone()
            })
            .collect();
        let mut annotation = format!("{name} : Int -> Int\n");
        let param = fresh("x", &mut names);
        let mut local = fresh("y", &mut names);
        if k == at {
            match plant {
                Some(Plant::UnknownName) => terms.push("zz".into()),
                Some(Plant::UnknownQualified) => terms.push("A.nope".into()),
                Some(Plant::NotExposed) => terms.push("A.hidden".into()),
                Some(Plant::Ambiguous) => terms.push("common".into()),
                Some(Plant::Shadowing) => local = param.clone(),
                Some(Plant::UnknownType) => annotation = format!("{name} : Nope -> Int\n"),
                Some(Plant::ExposingMissing | Plant::MissingModule) | None => {}
            }
        }
        let sum = terms.join(" + ");
        let body = match rng.below(3) {
            0 => format!(
                "    let\n        {local} =\n            {sum}\n    in\n    {local} + {param}\n"
            ),
            1 => format!("    (\\{local} -> {local} + {sum}) {param}\n"),
            _ => format!(
                "    let\n        {local} =\n            {sum}\n    in\n    case T1 of\n        T1 ->\n            {local}\n\n        T2 ->\n            {param}\n"
            ),
        };
        let forced = k == at && plant == Some(Plant::UnknownType);
        let annotated = if forced || rng.below(2) == 0 { annotation } else { String::new() };
        defs.push(format!("{annotated}{name} {param} =\n{body}"));
        own.push(format!("({name} 1)"));
    }
    let main = format!("{head}\n\n{}", defs.join("\n\n"));
    Program {
        modules: vec![
            ("A.nuni".into(), a_text),
            ("B.nuni".into(), b_text),
            ("Main.nuni".into(), main),
        ],
    }
}

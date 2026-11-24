//! The `.elmo` decoder and the oracle side of the Check R digest (milestone 3, checkpoint 1).
//!
//! The spike module (`tests/parity-fixtures/m3-elmo-spike`) holds the shapes where Elm's
//! optimized output reorders the source: record fields, `let` definitions, `case` branches, a
//! self tail call and a mutually recursive pair. Its expected digests are worked by hand from
//! the source, never from the decoder. The corpus test decodes every cached `.elmo`.
//! Needs the oracle (and, for the corpus test, the fetched corpus).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use nuni_parity::elmo::{digest, read_elmo};
use nuni_parity::oracle::{Oracle, Variant};

/// Every binop target of elm/core 1.0.5 (from its `artifacts.dat` in the oracle's home), plus
/// `Basics.negate`: the oracle side's operator functions, read from Elm's own output.
fn core_targets(oracle: &Oracle) -> BTreeSet<String> {
    let home = oracle.ensure_elm_home().expect("the oracle's home");
    let dat = std::fs::read(home.join("0.19.1/packages/elm/core/1.0.5/artifacts.dat"))
        .expect("elm/core's artifacts.dat");
    nuni_parity::elmo::artifacts_targets(&dat, "elm/core").expect("decodes")
}

#[test]
fn the_spike_digests_ignore_elms_reorderings() {
    let Some(oracle) =
        nuni_parity::testing::oracle_or_skip(nuni_parity::oracle::default_cache_root().unwrap())
    else {
        return;
    };
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity-fixtures/m3-elmo-spike");
    let out = oracle.run(&dir, Variant::Pristine, &["src/Main.elm".to_owned()]).expect("builds");
    let bytes = out.elmo.get("Main.elmo").expect("a Main.elmo");
    let targets = core_targets(&oracle);
    let defs = nuni_base::on_big_stack(|| read_elmo(bytes)).expect("decodes");
    let got: BTreeMap<String, String> =
        defs.iter().map(|d| (d.global.name.clone(), digest(d, &targets))).collect();

    let b = |op: &str| format!("elm/core:Basics.{op}");
    let call = |op: &str, args: &str| format!("{}({args})", b(op));
    let set = |xs: &[&str]| xs.join(",");
    let want: BTreeMap<String, String> = [
        ("f", " ; ".to_owned()),
        // `a + f (b * c)`: `mul` sits under `f`, so it is a tree of its own.
        (
            "ops",
            format!(
                "{} ; {} {}",
                set(&["app:Main.f", &b("add"), &b("mul")]),
                call("add", "_,_"),
                call("mul", "_,_")
            ),
        ),
        (
            "precedence",
            format!(
                "{} ; {}",
                set(&[&b("add"), &b("mul")]),
                call("add", &format!("_,{}", call("mul", "_,_")))
            ),
        ),
        (
            "pipe",
            format!(
                "{} ; {}",
                set(&["app:Main.f", &b("apR")]),
                call("apR", &format!("{},_", call("apR", "_,_")))
            ),
        ),
        ("neg", format!("{} ; {}", b("negate"), call("negate", "_"))),
        // Fields come sorted by name in the `.elmo` (`a` before `b`); the multiset is the same.
        (
            "record",
            format!(
                "{} ; {} {}",
                set(&[&b("add"), &b("mul")]),
                call("add", "_,_"),
                call("mul", "_,_")
            ),
        ),
        (
            "cases",
            format!(
                "{} ; {} {} {}",
                set(&[&b("add"), &b("mul"), &b("sub")]),
                call("add", "_,_"),
                call("mul", "_,_"),
                call("sub", "_,_")
            ),
        ),
        (
            "lets",
            format!(
                "{} ; {} {} {}",
                set(&[&b("add"), &b("mul"), &b("sub")]),
                call("add", "_,_"),
                call("mul", "_,_"),
                call("sub", "_,_")
            ),
        ),
        // The self call is a `TailCall`: no global, so `count` is not in its own `G`.
        (
            "count",
            format!(
                "{} ; {} {}",
                set(&[&b("le"), &b("sub")]),
                call("le", "_,_"),
                call("sub", "_,_")
            ),
        ),
        // `True`/`False` are `Bool` literals, not constructor references.
        (
            "isEven",
            format!(
                "{} ; {} {}",
                set(&["app:Main.isOdd", &b("eq"), &b("sub")]),
                call("eq", "_,_"),
                call("sub", "_,_")
            ),
        ),
        (
            "isOdd",
            format!(
                "{} ; {} {}",
                set(&["app:Main.isEven", &b("eq"), &b("sub")]),
                call("eq", "_,_"),
                call("sub", "_,_")
            ),
        ),
        // Constructors as values: `VarGlobal` (`Just`), `VarBox` (`Box`), `VarEnum` (`Green`).
        ("maybe", "elm/core:Maybe.Just ; ".to_owned()),
        ("boxed", "app:Main.Box ; ".to_owned()),
        ("color", "app:Main.Green ; ".to_owned()),
        // Constructors in patterns are not globals.
        ("unbox", " ; ".to_owned()),
        ("isRed", " ; ".to_owned()),
        // `VarDebug` is `elm/core:Debug.*`, whatever module uses it.
        ("logged", "elm/core:Debug.log ; ".to_owned()),
        // A record alias's constructor is a definition of its own, and a global where used.
        ("Point", " ; ".to_owned()),
        ("origin", "app:Main.Point ; ".to_owned()),
        // A port is not a definition, but a reference to it is a global.
        ("send", "app:Main.out ; ".to_owned()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    assert_eq!(got, want);
}

#[test]
fn every_cached_corpus_elmo_decodes() {
    let Some(members) = nuni_parity::testing::corpus_members_or_skip() else { return };
    let (mut files, mut defs, mut problems) = (0usize, 0usize, Vec::new());
    for m in &members {
        let Some(outcome) = &m.outcome else { continue };
        for (name, bytes) in &outcome.elmo {
            files += 1;
            match nuni_base::on_big_stack(|| read_elmo(bytes)) {
                Ok(d) => defs += d.len(),
                Err(e) => problems.push(format!("{} {name}: {e}", m.key)),
            }
        }
    }
    eprintln!("decoded {files} corpus .elmo files, {defs} top-level definitions");
    assert!(files > 1000, "too few .elmo files: {files}");
    assert!(
        problems.is_empty(),
        "{} failures, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}

#[test]
fn an_effect_managers_generated_command_is_a_global() {
    // elm/core's `Task.perform toMessage task = command (Perform (map toMessage task))`: `command`
    // is generated for the effect manager (`Optimize/Module.hs:130-151`); `Perform` is the
    // single-constructor `MyCmd` (a `VarBox`). Hand-worked from `Task.elm` 1.0.5.
    let Some(members) = nuni_parity::testing::corpus_members_or_skip() else { return };
    let Some(oracle) =
        nuni_parity::testing::oracle_or_skip(nuni_parity::oracle::default_cache_root().unwrap())
    else {
        return;
    };
    let core =
        members.iter().find(|m| m.key == "elm/core@1.0.5").expect("elm/core is a corpus root");
    let bytes = core.outcome.as_ref().and_then(|o| o.elmo.get("Task.elmo")).expect("Task.elmo");
    let defs = nuni_base::on_big_stack(|| read_elmo(bytes)).expect("decodes");
    // Kernel references are not globals: `andThen = Elm.Kernel.Scheduler.andThen`.
    let and_then = defs.iter().find(|d| d.global.name == "andThen").expect("andThen");
    assert_eq!(digest(and_then, &core_targets(&oracle)), " ; ");
    let perform = defs.iter().find(|d| d.global.name == "perform").expect("perform");
    assert_eq!(
        digest(perform, &core_targets(&oracle)),
        "elm/core:Task.Perform,elm/core:Task.command,elm/core:Task.map ; "
    );
}

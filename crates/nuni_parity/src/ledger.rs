//! The deviations ledger, `parity/ledger.toml` (architecture: Data formats, "Deviations
//! ledger"): each place nuni knowingly differs from elm 0.19.1, with the conformance test that
//! shows it. A test that cites an entry is judged against its header alone, and the ledger
//! counts how often each entry fires.

use std::path::Path;

/// One entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Its identifier, cited by `-- ledger: <id>`.
    pub id: String,
    /// `normalize`, `adopt-fix`, `decline-bug` or `exclude`.
    pub kind: String,
    /// The Elm versions it concerns.
    pub versions: String,
    /// What differs.
    pub description: String,
    /// Its conformance test, relative to `tests/conformance`.
    pub test: String,
}

/// The ledger's entries, in file order.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let mut out: Vec<Entry> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[entry]]" {
            out.push(Entry::default());
            continue;
        }
        let at = |e: &str| format!("ledger line {}: {e}", n + 1);
        let (key, value) = line.split_once('=').ok_or_else(|| at("expected `key = \"value\"`"))?;
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .ok_or_else(|| at("expected a quoted value"))?
            .to_owned();
        let e = out.last_mut().ok_or_else(|| at("a field before `[[entry]]`"))?;
        match key.trim() {
            "id" => e.id = value,
            "kind" => e.kind = value,
            "versions" => e.versions = value,
            "description" => e.description = value,
            "test" => e.test = value,
            other => return Err(at(&format!("unknown field {other:?}"))),
        }
    }
    for e in &out {
        if e.id.is_empty() || e.test.is_empty() {
            return Err(format!("ledger entry {:?} needs an `id` and a `test`", e.id));
        }
        if !matches!(e.kind.as_str(), "normalize" | "adopt-fix" | "decline-bug" | "exclude") {
            return Err(format!("ledger entry {}: unknown kind {:?}", e.id, e.kind));
        }
    }
    Ok(out)
}

/// The oracle crashes the ledger explains, by entry id: the text a crash's first line holds.
/// Each has a reduced conformance test (the entry's `test`) on which elm crashes that way.
pub const ORACLE_CRASHES: &[(&str, &str)] = &[
    (
        "unannotated-oracle-crash",
        "Data/Vector/Generic/Mutable.hs:703 (modify): index out of bounds",
    ),
    ("unannotated-oracle-crash-map", "Map.!: given key is not an element in the map"),
];

/// The ledger entry explaining an oracle crash whose first line is `why`, if any.
pub fn crash_entry<'e>(entries: &'e [Entry], why: &str) -> Option<&'e Entry> {
    ORACLE_CRASHES
        .iter()
        .filter(|(_, sig)| why.contains(sig))
        .find_map(|(id, _)| entries.iter().find(|e| e.id == *id))
}

/// `repo/parity/ledger.toml`; empty when the file does not exist.
pub fn load(repo: &Path) -> Result<Vec<Entry>, String> {
    match std::fs::read_to_string(repo.join("parity/ledger.toml")) {
        Ok(t) => parse(&t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("parity/ledger.toml: {e}")),
    }
}

/// The ledger's rules for corpus comparisons, keyed by entry id: each mismatch one explains
/// moves to `report.ledger_fired` (`<id>: <line>`); any other stays a mismatch.
///
/// `ill-typed-recursive-group`: elm 0.19.1's solver loses constraints in unannotated
/// recursive groups (elm/compiler#2274): it accepts ill-typed ones and gives their members
/// types too general, fixed by a later use or taken from another definition, which then reach
/// every definition using them. For a member of a recursive group of two or more definitions
/// with an unannotated one (top-level, or a `let` group: then the top-level definition holding
/// it), or a definition referring to one (transitively,
/// across the project's modules), Elm's type is no oracle: a type mismatch there is explained
/// (recheck, I7, still covers nuni's type), as is a nuni rejection whose Types errors all lie
/// in such definitions, an Elm rejection whose first error does, and a module blocked by
/// explained rejections (Elm blocked it, so whatever nuni says of it, Elm said nothing). A
/// definition whose type Elm prints right still carries the bug: its variables may not be
/// generic inside Elm, and its users' types come out wrong (CP6 review round 1:
/// hallelujahdrive/elm-croppie's `resultDecoder` matches, `onResult` does not). A value nuni
/// does not have (`nuni None`) is never explained.
pub fn apply_corpus_rules(entries: &[Entry], report: &mut crate::run::Report) {
    const RECURSIVE_GROUP: &str = "ill-typed-recursive-group";
    if !entries.iter().any(|e| e.id == RECURSIVE_GROUP) {
        return;
    }
    let f = &report.facts;
    let module_of = |line: &str| line.split(':').next().unwrap_or("").to_owned();
    // The affected definitions: the groups' members, then whatever refers to an affected one
    // (Elm's wrong types reach every user), across the project's modules, to a fixpoint.
    let mut affected: std::collections::BTreeSet<(String, String)> = f
        .unannotated_recursive
        .iter()
        .flat_map(|(m, ds)| ds.iter().map(move |d| (m.clone(), d.clone())))
        .collect();
    loop {
        let before = affected.len();
        for (m, defs) in &f.refs {
            for (d, targets) in defs {
                if targets.iter().any(|t| affected.contains(t)) {
                    affected.insert((m.clone(), d.clone()));
                }
            }
        }
        if affected.len() == before {
            break;
        }
    }
    let hit = |m: &str, d: &str| affected.contains(&(m.to_owned(), d.to_owned()));
    let mut explained: std::collections::BTreeSet<String> = Default::default();
    let mut fired = Vec::new();
    let mut changed = true;
    while changed {
        changed = false;
        let mut keep = Vec::new();
        for line in std::mem::take(&mut report.mismatches) {
            let module = module_of(&line);
            let ours = if let Some((m, d)) = module.rsplit_once('.')
                && line[module.len()..].starts_with(": oracle Some(")
            {
                !line.ends_with("nuni None") && hit(m, d)
            } else if line.ends_with("nuni reject (types)") {
                let errs = f.type_error_defs.get(&module);
                let ok = errs.is_some_and(|e| !e.is_empty() && e.iter().all(|d| hit(&module, d)));
                if ok {
                    explained.insert(module.clone());
                }
                ok
            } else if line.ends_with("oracle reject (types), nuni accept") {
                // Elm's own error, in an affected definition (a use against a type it fixed).
                let line_no = report
                    .oracle
                    .iter()
                    .find(|r| r.module == module)
                    .and_then(|r| r.first_error.as_ref())
                    .map(|reg| reg.start[0]);
                let def = line_no.and_then(|l| {
                    f.def_lines
                        .get(&module)?
                        .iter()
                        .find(|&&(s, e, _)| s <= l && l <= e)
                        .map(|(_, _, d)| d.clone())
                });
                let ok = def.is_some_and(|d| hit(&module, &d));
                if ok {
                    explained.insert(module.clone());
                }
                ok
            } else if line.ends_with("nuni blocked") || line.contains(": oracle blocked, nuni ") {
                let ok = f
                    .imports
                    .get(&module)
                    .is_some_and(|is| is.iter().any(|i| explained.contains(i)));
                if ok {
                    explained.insert(module.clone());
                }
                ok
            } else {
                false
            };
            if ours {
                fired.push(format!("{RECURSIVE_GROUP}: {line}"));
                changed = true;
            } else {
                keep.push(line);
            }
        }
        report.mismatches = keep;
    }
    report.ledger_fired.extend(fired);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_parse_and_bad_ones_are_refused() {
        let l = parse("# c\n[[entry]]\nid = \"a\"\nkind = \"exclude\"\nversions = \"0.19.1\"\ndescription = \"d\"\ntest = \"t.elm\"\n").unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].id.as_str(), l[0].test.as_str()), ("a", "t.elm"));
        assert!(parse("[[entry]]\nid = \"a\"\nkind = \"maybe\"\ntest = \"t\"\n").is_err());
        assert!(parse("id = \"a\"\n").is_err());
        assert!(parse("[[entry]]\nkind = \"exclude\"\n").is_err());
    }

    #[test]
    fn the_recursive_group_rule_explains_only_its_own_mismatches() {
        let entries = parse(
            "[[entry]]\nid = \"ill-typed-recursive-group\"\nkind = \"decline-bug\"\nversions = \"0.19.1\"\ndescription = \"d\"\ntest = \"t.elm\"\n",
        )
        .unwrap();
        let mut r = crate::run::Report::default();
        r.facts.unannotated_recursive.insert("A".into(), ["f".into(), "g".into()].into());
        r.facts.unannotated_recursive.insert("B".into(), Default::default());
        r.facts.type_error_defs.insert("A".into(), ["g".into()].into());
        r.facts.imports.insert("C".into(), vec!["A".into()]);
        // `G` imports only `D`, whose mismatches are types alone: no rejection explains it.
        r.facts.imports.insert("G".into(), vec!["D".into()]);
        r.facts.imports.insert("H".into(), vec!["C".into()]);
        // `E.p` is in a group and matches; its user `F.u` is affected all the same.
        r.facts.unannotated_recursive.insert("E".into(), ["p".into(), "q".into()].into());
        r.facts
            .refs
            .insert("F".into(), [("u".to_owned(), vec![("E".to_owned(), "p".to_owned())])].into());
        // `D.user` refers to `A.f`: its type is affected too.
        r.facts.refs.insert(
            "D".into(),
            [("user".to_owned(), vec![("A".to_owned(), "f".to_owned())])].into(),
        );
        r.mismatches = vec![
            "D.user: oracle Some(\"t0\"), nuni Some(\"elm/core:Basics.Int\")".into(),
            // Affected: Elm's type is no oracle there, whatever it is.
            "A.g: oracle Some(\"elm/core:Basics.Int\"), nuni Some(\"elm/core:String.String\")"
                .into(),
            "A.f: oracle Some(\"t0 -> t1\"), nuni Some(\"t0 -> t0\")".into(),
            "C: oracle accept, nuni blocked".into(),
            "A: oracle accept, nuni reject (types)".into(),
            "B.h: oracle Some(\"Int\"), nuni Some(\"Float\")".into(),
            "F.u: oracle Some(\"Int\"), nuni Some(\"Float\")".into(),
            "G: oracle accept, nuni blocked".into(),
            // Elm blocked behind an explained rejection: nuni's own error is not judged.
            "H: oracle blocked, nuni reject (names)".into(),
            // A value nuni dropped is never Elm's bug.
            "A.k: oracle Some(\"Int\"), nuni None".into(),
        ];
        apply_corpus_rules(&entries, &mut r);
        assert_eq!(
            r.mismatches,
            [
                "B.h: oracle Some(\"Int\"), nuni Some(\"Float\")",
                "G: oracle accept, nuni blocked",
                "A.k: oracle Some(\"Int\"), nuni None",
            ]
        );
        assert_eq!(r.ledger_fired.len(), 7, "{:?}", r.ledger_fired);
    }
}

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
/// types too general or fixed by a later use. A type mismatch on a member of a top-level
/// recursive group of two or more definitions with an unannotated one is explained, as is a
/// rejection whose Types errors all lie in such groups, and a module blocked by explained
/// ones.
pub fn apply_corpus_rules(entries: &[Entry], report: &mut crate::run::Report) {
    const RECURSIVE_GROUP: &str = "ill-typed-recursive-group";
    if !entries.iter().any(|e| e.id == RECURSIVE_GROUP) {
        return;
    }
    let f = &report.facts;
    let rec = |m: &str, d: &str| f.unannotated_recursive.get(m).is_some_and(|s| s.contains(d));
    let mut explained: std::collections::BTreeSet<String> = Default::default();
    let mut fired = Vec::new();
    let mut changed = true;
    while changed {
        changed = false;
        let mut keep = Vec::new();
        for line in std::mem::take(&mut report.mismatches) {
            let module = line.split(':').next().unwrap_or("").to_owned();
            let ours = if let Some((m, d)) = module.rsplit_once('.')
                && line[module.len()..].starts_with(": oracle Some(")
                && rec(m, d)
            {
                explained.insert(m.to_owned());
                true
            } else if line.ends_with("nuni reject (types)") {
                let errs = f.type_error_defs.get(&module);
                let ok = errs.is_some_and(|e| !e.is_empty() && e.iter().all(|d| rec(&module, d)));
                if ok {
                    explained.insert(module.clone());
                }
                ok
            } else if line.ends_with("nuni blocked") {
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
        r.mismatches = vec![
            "A.f: oracle Some(\"a -> b\"), nuni Some(\"a -> a\")".into(),
            "C: oracle accept, nuni blocked".into(),
            "A: oracle accept, nuni reject (types)".into(),
            "B.h: oracle Some(\"Int\"), nuni Some(\"Float\")".into(),
        ];
        apply_corpus_rules(&entries, &mut r);
        assert_eq!(r.mismatches, ["B.h: oracle Some(\"Int\"), nuni Some(\"Float\")"]);
        assert_eq!(r.ledger_fired.len(), 3, "{:?}", r.ledger_fired);
    }
}

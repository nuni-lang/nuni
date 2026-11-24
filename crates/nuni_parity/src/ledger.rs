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
}

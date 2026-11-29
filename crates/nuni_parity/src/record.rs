//! Parity records: what the harness writes for the oracle and for nuni, one JSON object per
//! module per line (architecture plan, Data formats, "Parity record").
//!
//! Records from the two tools are joined by `(project, module)` and compared field by field
//! by the comparator in `run`. This module only owns the format.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

use nuni_base::Phase;
use serde::{Deserialize, Serialize};

/// A module's verdict.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// Accepted.
    Accept,
    /// Rejected in `phase`.
    Reject,
    /// Not checked because a transitive import was rejected.
    Blocked,
    /// Member of an import cycle; Elm fails the whole build.
    ProjectError,
    /// A resource limit fired.
    Limit,
    /// An internal error (a caught panic on the nuni side).
    Internal,
    /// Excluded from comparison, with a `reason`. An oracle failure (a run that produced no
    /// verdict: timeout, crash, network, unexpected report) is recorded as `excluded` with a
    /// reason starting `oracle-failure`.
    Excluded,
}

/// Serializes an optional [`Phase`] by its lowercase name (`Phase::as_str`), rejecting any
/// other spelling on input, so a misspelled phase fails to read instead of surfacing later
/// as a Gate A mismatch.
mod phase_name {
    use nuni_base::Phase;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(p: &Option<Phase>, s: S) -> Result<S::Ok, S::Error> {
        match p {
            Some(p) => s.serialize_some(p.as_str()),
            None => s.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Phase>, D::Error> {
        match Option::<String>::deserialize(d)? {
            None => Ok(None),
            Some(name) => Phase::parse(&name)
                .map(Some)
                .ok_or_else(|| serde::de::Error::custom(format!("unknown phase {name:?}"))),
        }
    }
}

/// A 1-based (line, Elm column) region.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Region {
    /// Start `[line, col]`.
    pub start: [u32; 2],
    /// End `[line, col]`.
    pub end: [u32; 2],
}

impl From<Region> for nuni_suite::header::Region {
    fn from(r: Region) -> Self {
        nuni_suite::header::Region { start: r.start, end: r.end }
    }
}

impl From<nuni_suite::header::Region> for Region {
    fn from(r: nuni_suite::header::Region) -> Self {
        Region { start: r.start, end: r.end }
    }
}

/// One module's parity record.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Record {
    /// `<author>/<pkg>@<ver>`, `app:<name>@<sha12>` or `test:<path>@<sha12>`.
    pub project: String,
    /// The module name, e.g. `A.B`.
    pub module: String,
    /// The verdict.
    pub verdict: Verdict,
    /// The rejecting phase for `reject`, else `null`.
    #[serde(default, with = "phase_name")]
    pub phase: Option<Phase>,
    /// Why the record is excluded, failed or limited, else `null`.
    pub reason: Option<String>,
    /// The first error's region (a metric, never compared as a gate).
    pub first_error: Option<Region>,
    /// Normalized types of every top-level definition, aliases expanded. Accepted modules only.
    #[serde(default)]
    pub types: BTreeMap<String, String>,
    /// Alias-preserving types (compared from M4).
    #[serde(default)]
    pub types_alias: BTreeMap<String, String>,
    /// Resolution digests (compared from M3).
    #[serde(default)]
    pub resolved: BTreeMap<String, String>,
}

impl Record {
    /// A record with only the identifying fields and a verdict.
    pub fn new(project: impl Into<String>, module: impl Into<String>, verdict: Verdict) -> Self {
        Record {
            project: project.into(),
            module: module.into(),
            verdict,
            phase: None,
            reason: None,
            first_error: None,
            types: BTreeMap::new(),
            types_alias: BTreeMap::new(),
            resolved: BTreeMap::new(),
        }
    }
}

/// Writes records as JSON Lines.
pub fn write_jsonl(out: &mut impl Write, records: &[Record]) -> io::Result<()> {
    for r in records {
        serde_json::to_writer(&mut *out, r).map_err(io::Error::other)?;
        out.write_all(b"\n")?;
    }
    Ok(())
}

/// Reads JSON Lines records. Blank lines are skipped.
pub fn read_jsonl(input: impl BufRead) -> io::Result<Vec<Record>> {
    let mut out = Vec::new();
    for (n, line) in input.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let r = serde_json::from_str(&line)
            .map_err(|e| io::Error::other(format!("record line {}: {e}", n + 1)))?;
        out.push(r);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonl_round_trips() {
        let mut a = Record::new("test:m1-literals@0123456789ab", "Main", Verdict::Accept);
        a.types.insert("x".into(), "number0".into());
        let mut b = Record::new("test:m1-syntax@0123456789ab", "Main", Verdict::Reject);
        b.phase = Some(Phase::Syntax);
        b.first_error = Some(Region { start: [1, 5], end: [1, 6] });
        let mut buf = Vec::new();
        write_jsonl(&mut buf, &[a.clone(), b.clone()]).unwrap();
        let text = String::from_utf8(buf.clone()).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains(r#""verdict":"reject""#));
        assert_eq!(read_jsonl(&buf[..]).unwrap(), vec![a, b]);
    }

    #[test]
    fn verdict_names_match_the_format() {
        let names: Vec<String> = [Verdict::ProjectError, Verdict::Excluded]
            .iter()
            .map(|v| serde_json::to_string(v).unwrap())
            .collect();
        assert_eq!(names, [r#""project-error""#, r#""excluded""#]);
    }

    #[test]
    fn phases_are_a_closed_set() {
        for p in Phase::ALL {
            let mut r = Record::new("p", "M", Verdict::Reject);
            r.phase = Some(p);
            let mut buf = Vec::new();
            write_jsonl(&mut buf, &[r.clone()]).unwrap();
            assert!(
                String::from_utf8_lossy(&buf).contains(&format!("\"phase\":\"{}\"", p.as_str()))
            );
            assert_eq!(read_jsonl(&buf[..]).unwrap(), vec![r]);
        }
        let bad = r#"{"project":"p","module":"M","verdict":"reject","phase":"Syntax","reason":null,"first_error":null}"#;
        assert!(read_jsonl(bad.as_bytes()).is_err(), "a wrongly cased phase must not be accepted");
        // A missing `phase` reads as `None`, like the other optional fields.
        let no_phase =
            r#"{"project":"p","module":"M","verdict":"accept","reason":null,"first_error":null}"#;
        assert_eq!(read_jsonl(no_phase.as_bytes()).unwrap()[0].phase, None);
    }
}

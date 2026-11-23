//! Parity records: what the harness writes for the oracle and for nuni, one JSON object per
//! module per line (architecture plan, Data formats, "Parity record").
//!
//! Records from the two tools are joined by `(project, module)` and compared field by field
//! by the comparator in `run`. This module only owns the format.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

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
    /// Excluded from comparison, with a `reason`.
    Excluded,
}

/// A 1-based (line, Elm column) region.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Region {
    /// Start `[line, col]`.
    pub start: [u32; 2],
    /// End `[line, col]`.
    pub end: [u32; 2],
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
    pub phase: Option<String>,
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
        b.phase = Some("syntax".into());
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
}

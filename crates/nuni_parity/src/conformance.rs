//! Conformance-test headers (architecture: Data formats, "Conformance tests").
//!
//! A test file (or a test directory's `Main.elm`) starts with header comment lines:
//!
//! ```text
//! -- nuni-test: <rule-id>[, <rule-id>]*
//! -- expect: accept | reject <phase>
//! -- expect-type: <def> : <normalized type>          (zero or more)
//! -- expect-resolved: <def> = <resolution digest>     (zero or more)
//! -- ledger: <id>                                     (when the oracle disagrees)
//! ```
//!
//! Header lines are leading `--` comments; the header ends at the first other line.

use nuni_base::Phase;

/// What a test expects.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Expect {
    /// The module is accepted.
    Accept,
    /// The module is rejected in this phase.
    Reject(Phase),
}

/// A parsed header.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Header {
    /// Spec rule IDs the test covers.
    pub rules: Vec<String>,
    /// The expected verdict, if stated.
    pub expect: Option<Expect>,
    /// Expected normalized types: `(definition, type)`.
    pub types: Vec<(String, String)>,
    /// Expected resolution digests: `(definition, digest)`.
    pub resolved: Vec<(String, String)>,
    /// A ledger entry that explains an oracle disagreement.
    pub ledger: Option<String>,
}

/// Parses a header. Unknown `-- key:` lines are errors, so typos never pass silently.
pub fn parse_header(text: &str) -> Result<Header, String> {
    let mut h = Header::default();
    for (n, line) in text.lines().enumerate() {
        let Some(rest) = line.strip_prefix("-- ") else { break };
        let Some((key, value)) = rest.split_once(':') else { break };
        let value = value.trim();
        let at = |e: String| format!("header line {}: {e}", n + 1);
        match key.trim() {
            "nuni-test" => h
                .rules
                .extend(value.split(',').map(|r| r.trim().to_owned()).filter(|r| !r.is_empty())),
            "expect" => {
                let mut words = value.split_whitespace();
                h.expect = Some(match (words.next(), words.next(), words.next()) {
                    (Some("accept"), None, None) => Expect::Accept,
                    (Some("reject"), Some(p), None) => Expect::Reject(
                        Phase::parse(p).ok_or_else(|| at(format!("unknown phase {p:?}")))?,
                    ),
                    _ => return Err(at(format!("bad expect {value:?}"))),
                });
            }
            "expect-type" => {
                let (def, ty) = value
                    .split_once(':')
                    .ok_or_else(|| at("expect-type needs `def : type`".into()))?;
                h.types.push((def.trim().to_owned(), ty.trim().to_owned()));
            }
            "expect-resolved" => {
                let (def, digest) = value
                    .split_once('=')
                    .ok_or_else(|| at("expect-resolved needs `def = digest`".into()))?;
                h.resolved.push((def.trim().to_owned(), digest.trim().to_owned()));
            }
            "ledger" => h.ledger = Some(value.to_owned()),
            other => return Err(at(format!("unknown header key {other:?}"))),
        }
    }
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_header_key() {
        let h = parse_header("-- nuni-test: lex.comment.nested, lex.x\n-- expect: reject types\n-- expect-type: f : t0 -> t0\n-- ledger: some-id\nmodule Main exposing (..)\n").unwrap();
        assert_eq!(h.rules, ["lex.comment.nested", "lex.x"]);
        assert_eq!(h.expect, Some(Expect::Reject(Phase::Types)));
        assert_eq!(h.types, [("f".to_owned(), "t0 -> t0".to_owned())]);
        assert_eq!(h.ledger.as_deref(), Some("some-id"));
    }

    #[test]
    fn rejects_unknown_keys_and_phases() {
        assert!(parse_header("-- expcet: accept\n").is_err());
        assert!(parse_header("-- expect: reject typos\n").is_err());
        assert!(parse_header("-- expect: maybe\n").is_err());
    }

    #[test]
    fn the_header_ends_at_the_first_other_line() {
        let h = parse_header(
            "-- expect: accept\nmodule Main exposing (..)\n-- expect: reject syntax\n",
        )
        .unwrap();
        assert_eq!(h.expect, Some(Expect::Accept));
    }
}

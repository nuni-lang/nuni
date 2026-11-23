//! Mapping the oracle's report titles to nuni phases.
//!
//! `elm make --report=json` gives each problem a title, a region and a message, but not its
//! error class. Gate A compares the rejecting *phase*, so the harness needs the class. It is
//! recovered from a committed table (`parity/elm-0.19.1-titles.tsv`) generated from the
//! reporting module each title is defined in (`compiler/src/Reporting/Error/*.hs` at 0.19.1):
//! Syntax, Import, Canonicalize (names), Type, Pattern and Main.
//!
//! Three rules complete the table:
//! - Syntax titles built at runtime (`"UNEXPECTED " ++ …`, `"STRAY "`, `"PROBLEM IN "`,
//!   `"UNFINISHED "`, in `Reporting/Error/Syntax.hs`) match by prefix.
//! - `TOO MANY ARGS` exists in both Canonicalize (a type given too many arguments:
//!   "The `X` type needs N arguments, but I see M instead") and Type (a value applied to too
//!   many arguments). The message decides, with whitespace collapsed because Elm wraps it;
//!   a message matching neither wording is unmapped.
//! - A title the table does not know is never guessed: [`phase_of`] returns `None`, and the
//!   record becomes `excluded` with reason `unmapped-title`.

use std::collections::HashMap;
use std::sync::OnceLock;

use nuni_base::Phase;

const TABLE: &str = include_str!("../../../parity/elm-0.19.1-titles.tsv");

const SYNTAX_PREFIXES: &[&str] = &["UNEXPECTED ", "STRAY ", "PROBLEM IN ", "UNFINISHED "];

fn table() -> &'static HashMap<&'static str, Vec<Phase>> {
    static T: OnceLock<HashMap<&'static str, Vec<Phase>>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = HashMap::new();
        for line in TABLE.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let (title, phases) = line.split_once('\t').expect("title<TAB>phases");
            if title.ends_with(' ') {
                continue; // a runtime prefix; handled by SYNTAX_PREFIXES
            }
            let phases =
                phases.split(',').map(|p| Phase::parse(p.trim()).expect("known phase")).collect();
            m.insert(title, phases);
        }
        m
    })
}

/// The phase a problem with this title (and message text) belongs to, or `None` when the
/// title is unknown or its message does not decide between the candidate phases.
pub fn phase_of(title: &str, message: &str) -> Option<Phase> {
    match table().get(title).map(Vec::as_slice) {
        Some([one]) => Some(*one),
        Some(_) if title == "TOO MANY ARGS" => {
            // Elm wraps messages at 80 columns (`Reporting/Doc.hs:274`), so match on the
            // text with whitespace collapsed.
            let text = message.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.contains("needs") && text.contains("but I see") {
                Some(Phase::Names) // Canonicalize: a type given too many arguments
            } else if (text.contains("expects") && text.contains("but it got"))
                || text.contains("is not a function, but it was given")
            {
                Some(Phase::Types) // Type: a value applied to too many arguments
            } else {
                None
            }
        }
        Some(_) => None,
        None => SYNTAX_PREFIXES.iter().any(|p| title.starts_with(p)).then_some(Phase::Syntax),
    }
}

/// The plain text of a `--report=json` message: strings and the `string` field of styled
/// chunks, concatenated.
pub fn message_text(message: &serde_json::Value) -> String {
    let mut out = String::new();
    if let Some(items) = message.as_array() {
        for item in items {
            match item {
                serde_json::Value::String(s) => out.push_str(s),
                other => out.push_str(other.get("string").and_then(|s| s.as_str()).unwrap_or("")),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_titles_map_to_their_class() {
        // Hand-checked against the file each title is defined in.
        let cases = [
            ("NO TABS", Phase::Syntax),
            ("MODULE NOT FOUND", Phase::Imports),
            ("NAMING ERROR", Phase::Names),
            ("SHADOWING", Phase::Names),
            ("CYCLIC VALUE", Phase::Names),
            ("NAME CLASH", Phase::Names),
            ("TYPE MISMATCH", Phase::Types),
            ("INFINITE TYPE", Phase::Types),
            ("MISSING PATTERNS", Phase::Patterns),
            ("BAD MAIN TYPE", Phase::Main),
        ];
        for (title, phase) in cases {
            assert_eq!(phase_of(title, ""), Some(phase), "{title}");
        }
    }

    #[test]
    fn runtime_syntax_titles_match_by_prefix() {
        assert_eq!(phase_of("UNEXPECTED KEYWORD", ""), Some(Phase::Syntax));
        assert_eq!(phase_of("STRAY RIGHT PAREN", ""), Some(Phase::Syntax));
        assert_eq!(phase_of("UNFINISHED LET", ""), Some(Phase::Syntax));
    }

    #[test]
    fn too_many_args_is_decided_by_the_message() {
        let names = "The `Maybe` type needs 1 argument, but I see 2 instead:";
        let types = "The `f` function expects 1 argument, but it got 2 instead.";
        assert_eq!(phase_of("TOO MANY ARGS", names), Some(Phase::Names));
        assert_eq!(phase_of("TOO MANY ARGS", types), Some(Phase::Types));
        // Wrapped at 80 columns by Elm's pretty printer.
        let wrapped = "The `ThisIsAQuiteLongTypeAliasNameForTestingXYZWV` type needs 1 argument, but I\nsee 2 instead:";
        assert_eq!(phase_of("TOO MANY ARGS", wrapped), Some(Phase::Names));
        let not_fn = "This value is not a function, but it\nwas given 1 argument.";
        assert_eq!(phase_of("TOO MANY ARGS", not_fn), Some(Phase::Types));
        assert_eq!(phase_of("TOO MANY ARGS", "some other wording"), None);
    }

    #[test]
    fn unknown_titles_are_never_guessed() {
        assert_eq!(phase_of("A TITLE ELM NEVER WROTE", ""), None);
        assert_eq!(phase_of("", ""), None);
    }

    #[test]
    fn message_text_joins_plain_and_styled_chunks() {
        let m = serde_json::json!(["I see ", {"bold": true, "string": "x"}, " here"]);
        assert_eq!(message_text(&m), "I see x here");
    }
}

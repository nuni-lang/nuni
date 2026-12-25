//! Problems as a reader sees them: at length for people, on one line each for tools that
//! read lines (`--message-format short`), and as JSON for editors and agents.

use std::fmt::Write as _;
use std::io::IsTerminal as _;

use elmx_base::{DiagKind, Diagnostic, LineIndex, Span, codes};
use elmx_syntax::dump::json_str;

/// How problems are written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// A title, the source and an explanation, on stderr.
    Human,
    /// `FILE:LINE:COLUMN: KIND [PHASE CODE]: MESSAGE`, on stderr.
    Short,
    /// An object per line, on stdout.
    Json,
}

impl Format {
    /// Its name as an option's value.
    pub fn parse(s: &str) -> Option<Format> {
        Some(match s {
            "human" => Format::Human,
            "short" => Format::Short,
            "json" => Format::Json,
            _ => return None,
        })
    }
}

/// A module's source, to show parts of.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    /// The file as named in messages.
    pub path: &'a str,
    /// Its bytes.
    pub text: &'a [u8],
    /// Its lines.
    pub index: &'a LineIndex,
}

/// Whether to color what goes to stderr.
pub fn colors() -> bool {
    std::io::stderr().is_terminal()
        && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        && std::env::var_os("TERM").is_none_or(|v| v != "dumb")
}

/// `d` in `format`.
pub fn render(d: &Diagnostic, source: Source<'_>, format: Format, color: bool) -> String {
    match format {
        Format::Human => human(d, source, color),
        Format::Short => short(d, source),
        Format::Json => json(d, source),
    }
}

fn kind(d: &Diagnostic) -> &'static str {
    match d.kind {
        DiagKind::Error => "error",
        DiagKind::Limit => "limit",
        DiagKind::Internal => "internal error",
        DiagKind::Note => "note",
    }
}

fn short(d: &Diagnostic, source: Source<'_>) -> String {
    let p = source.index.elm_position(source.text, d.primary.start);
    let (kind, phase) = (kind(d), d.phase.as_str());
    format!("{}:{}:{}: {kind} [{phase} {}]: {}\n", source.path, p.line, p.col, d.code.0, d.message)
}

// JSON.

fn json(d: &Diagnostic, source: Source<'_>) -> String {
    let place = |s: Span| {
        let at = |offset| {
            let p = source.index.elm_position(source.text, offset);
            format!("{{\"byte\":{offset},\"line\":{},\"column\":{}}}", p.line, p.col)
        };
        format!("\"start\":{},\"end\":{}", at(s.start), at(s.end))
    };
    let mut out = format!(
        "{{\"kind\":{},\"code\":{},\"phase\":{},\"title\":{},\"file\":{},{},\"message\":{}",
        json_str(kind(d)),
        d.code.0,
        json_str(d.phase.as_str()),
        json_str(title(d)),
        json_str(source.path),
        place(d.primary),
        json_str(&d.message)
    );
    if let Some(e) = &d.explained {
        let _ =
            write!(out, ",\"explanation\":{}", json_str(&format!("{}\n\n{}", e.above, e.below)));
    }
    out.push_str(",\"fixes\":[");
    for (i, fix) in d.fixes.iter().enumerate() {
        let edits: Vec<String> = fix
            .edits
            .iter()
            .map(|(at, new)| format!("{{{},\"text\":{}}}", place(*at), json_str(new)))
            .collect();
        let comma = if i > 0 { "," } else { "" };
        let (title, edits) = (json_str(&fix.title), edits.join(","));
        let _ = write!(out, "{comma}{{\"title\":{title},\"edits\":[{edits}]}}");
    }
    out.push_str("]}\n");
    out
}

// For people.

/// The width of a title's line.
const WIDTH: usize = 80;
/// The most lines of source shown.
const LINES: u32 = 8;
/// The most characters of a line shown.
const COLUMNS: usize = 140;

fn human(d: &Diagnostic, source: Source<'_>, color: bool) -> String {
    let at = seen(d.primary, source.text);
    let paint = |code: &str, text: &str| match color {
        true => format!("\x1b[{code}m{text}\x1b[0m"),
        false => text.to_owned(),
    };
    let p = source.index.elm_position(source.text, at.start);
    let place = format!("{}:{}:{}", source.path, p.line, p.col);
    let title = title(d);
    let dashes = WIDTH.saturating_sub(title.len() + place.chars().count() + 5).max(2);
    let mut out = paint("36", &format!("-- {title} {} {place}", "-".repeat(dashes)));
    out.push_str("\n\n");
    let (above, below) = match &d.explained {
        Some(e) => (e.above.clone(), e.below.as_str()),
        None => (sentence(&d.message, ':'), ""),
    };
    let _ = write!(out, "{above}\n\n");
    excerpt(&mut out, at, source, &paint);
    if !below.is_empty() {
        out.push('\n');
        for line in below.lines() {
            let line = match line.strip_prefix("Hint:") {
                Some(rest) => format!("{}{rest}", paint("4", "Hint") + ":"),
                None if line.starts_with("    ") => paint("33", line),
                None => line.to_owned(),
            };
            let _ = writeln!(out, "{}", wrap(&line));
        }
    }
    if d.kind == DiagKind::Internal {
        out.push_str("\nThis is a mistake in elmx, not in your program.\n");
    }
    out.push('\n');
    out
}

/// `at`, or what comes before it if it is on a blank line or past the end: what should
/// follow that is missing.
fn seen(at: Span, text: &[u8]) -> Span {
    let start = (at.start as usize).min(text.len());
    let line = text[..start].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let end = text[start..].iter().position(|&b| b == b'\n').map_or(text.len(), |i| start + i);
    if !text[line..end].iter().all(u8::is_ascii_whitespace) {
        return at;
    }
    match text[..line].iter().rposition(|b| !b.is_ascii_whitespace()) {
        Some(last) => Span::new(at.file, last as u32 + 1, last as u32 + 1),
        None => at,
    }
}

/// `line` broken at spaces to stay within the width; an indented one is left as it is.
fn wrap(line: &str) -> String {
    if line.starts_with(' ') || line.starts_with('\x1b') && line.contains("    ") {
        return line.to_owned();
    }
    let mut out = String::with_capacity(line.len());
    let mut width = 0;
    let mut code = false;
    let mut word = String::new();
    // Words end at spaces outside backquotes.
    for c in line.chars().chain([' ']) {
        code ^= c == '`';
        if c != ' ' || code {
            word.push(c);
            continue;
        }
        let n = word.chars().count();
        if width > 0 && width + 1 + n > WIDTH {
            out.push('\n');
            width = 0;
        } else if width > 0 {
            out.push(' ');
            width += 1;
        }
        out.push_str(&word);
        width += n;
        word.clear();
    }
    out.push_str(&word);
    out
}

/// `s` with a capital first and `end` last.
fn sentence(s: &str, end: char) -> String {
    let mut chars = s.trim_end_matches(['.', ':']).chars();
    let first = chars.next().into_iter().flat_map(char::to_uppercase);
    first.chain(chars).chain([end]).collect()
}

/// The lines `at` covers: one with the part underlined, several with a mark before each.
fn excerpt(out: &mut String, at: Span, source: Source<'_>, paint: &dyn Fn(&str, &str) -> String) {
    // An end at the start of a line is the end of the one before.
    let (from, mut to) = (
        source.index.elm_position(source.text, at.start),
        source.index.elm_position(source.text, at.end),
    );
    if to.col == 1 && to.line > from.line {
        to = source.index.elm_position(source.text, at.end - 1);
        to.col += 1;
    }
    let last = to.line.min(from.line + LINES - 1);
    let gutter = last.to_string().len();
    let start =
        source.text[..at.start as usize].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let lines = source.text[start..].split(|&b| b == b'\n').zip(from.line..=last);
    let one = from.line == to.line;
    for (line, n) in lines {
        let line = String::from_utf8_lossy(line.strip_suffix(b"\r").unwrap_or(line));
        // Of a very long line, the part around the problem.
        let skip = match one {
            true if line.chars().count() > COLUMNS => {
                (from.col as usize).saturating_sub(COLUMNS / 2)
            }
            _ => 0,
        };
        let cut = line.chars().count() > skip + COLUMNS;
        let shown: String = line.chars().skip(skip).take(COLUMNS).collect();
        let more = if cut { "…" } else { "" };
        let mark = if one { " ".to_owned() } else { paint("31", ">") };
        let _ = writeln!(out, "{}", format!("{n:>gutter$}|{mark}{shown}{more}").trim_end());
        if one {
            let before = (from.col as usize - 1).saturating_sub(skip);
            let width = (to.col.saturating_sub(from.col) as usize).clamp(1, COLUMNS);
            let width = width.min(shown.chars().count().saturating_sub(before).max(1));
            let carets = paint("31", &"^".repeat(width));
            let _ = writeln!(out, "{}{carets}", " ".repeat(gutter + 2 + before));
        }
    }
    if last < to.line {
        let _ = writeln!(out, "{:>gutter$}|{} …", "", paint("31", ">"));
    }
}

/// What a kind of problem is called.
fn title(d: &Diagnostic) -> &'static str {
    match d.kind {
        DiagKind::Limit => return "LIMIT",
        DiagKind::Internal => return "INTERNAL ERROR",
        DiagKind::Error | DiagKind::Note => {}
    }
    match d.code {
        codes::PARSE_ERROR => "SYNTAX ERROR",
        codes::TAB => "TAB",
        codes::ANNOTATION_NAME_MISMATCH => "NAME MISMATCH",
        codes::UNTERMINATED_COMMENT => "ENDLESS COMMENT",
        codes::UNTERMINATED_LITERAL => "ENDLESS STRING",
        codes::INVALID_CHARACTER => "UNEXPECTED CHARACTER",
        codes::UNSUPPORTED_SYNTAX => "UNSUPPORTED SYNTAX",
        codes::MODULE_NAME_MISMATCH => "MODULE NAME MISMATCH",
        codes::DECLARATION_INDENTED => "UNEXPECTED INDENTATION",
        codes::MODULE_NAME_MISSING => "MODULE NAME MISSING",
        codes::BAD_NAME => "BAD NAME",
        codes::BAD_NUMBER => "BAD NUMBER",
        codes::BAD_ESCAPE => "UNKNOWN ESCAPE",
        codes::BAD_CHAR => "BAD CHARACTER",
        codes::UNEXPECTED_PORT | codes::NO_PORTS | codes::PORTS_IN_PACKAGE | codes::BAD_PORT => {
            "PORT PROBLEM"
        }
        codes::EFFECT_OUTSIDE_KERNEL
        | codes::EFFECT_PROBLEM
        | codes::EFFECT_MAP_NOT_POLYMORPHIC => "EFFECT MODULE PROBLEM",
        codes::NOT_UTF8 => "NOT UTF-8",
        codes::IMPORT_NOT_FOUND => "MODULE NOT FOUND",
        codes::IMPORT_AMBIGUOUS
        | codes::IMPORT_AMBIGUOUS_LOCAL
        | codes::IMPORT_AMBIGUOUS_FOREIGN => "AMBIGUOUS IMPORT",
        codes::IMPORT_CYCLE => "IMPORT CYCLE",
        codes::BLOCKED_BY => "NOT CHECKED",
        codes::UNBOUND_VARIABLE
        | codes::UNKNOWN_TYPE
        | codes::UNKNOWN_CTOR
        | codes::UNKNOWN_CLASS
        | codes::UNBOUND_TYPE_VARIABLE => "UNKNOWN NAME",
        codes::UNKNOWN_OPERATOR => "UNKNOWN OPERATOR",
        codes::SHADOWING => "SHADOWING",
        codes::DUPLICATE_PARAMETER
        | codes::NAME_CLASH
        | codes::DUPLICATE_TYPE
        | codes::DUPLICATE_CTOR
        | codes::DUPLICATE_TYPE_PARAM => "NAME CLASH",
        codes::DUPLICATE_FIELD => "DUPLICATE FIELD",
        codes::CYCLIC_VALUE => "CYCLIC VALUE",
        codes::EXPORT_NOT_FOUND | codes::EXPORT_DUPLICATE | codes::EXPORT_OPEN_ALIAS => {
            "BAD EXPORT"
        }
        codes::IMPORT_EXPOSING_NOT_FOUND
        | codes::IMPORT_CTOR_BY_NAME
        | codes::IMPORT_CLOSED_CLASS
        | codes::METHOD_BY_NAME
        | codes::IMPORT_OPEN_ALIAS => "BAD IMPORT",
        codes::AMBIGUOUS_NAME => "AMBIGUOUS NAME",
        codes::TYPE_ARITY | codes::PATTERN_ARITY => "WRONG NUMBER OF ARGUMENTS",
        codes::ALIAS_TYPE_VARIABLES => "ALIAS PROBLEM",
        codes::RECURSIVE_ALIAS => "RECURSIVE ALIAS",
        codes::TUPLE_TOO_LARGE => "TUPLE TOO LARGE",
        codes::PATTERN_RECORD_CTOR => "BAD PATTERN",
        codes::ANNOTATION_TOO_SHORT => "BAD ANNOTATION",
        codes::INFIX_CONFLICT => "PARENTHESES MISSING",
        codes::DEBUG_IN_PACKAGE => "DEBUG IN A PACKAGE",
        codes::CONTEXT_VARIABLE => "BAD CONTEXT",
        codes::CLASS_VARIABLE | codes::SUPERCLASS_CYCLE => "BAD CLASS",
        codes::NOT_A_METHOD
        | codes::MISSING_METHOD
        | codes::DUPLICATE_METHOD
        | codes::INSTANCE_HEAD
        | codes::ORPHAN_INSTANCE
        | codes::DUPLICATE_INSTANCE
        | codes::SUPERCLASS_INSTANCE => "BAD INSTANCE",
        codes::NO_INSTANCE => "MISSING INSTANCE",
        codes::MISSING_CONTEXT => "MISSING CONTEXT",
        codes::AMBIGUOUS_TYPE => "AMBIGUOUS TYPE",
        codes::KIND_MISMATCH => "INCOMPLETE TYPE",
        codes::BAD_DERIVING => "BAD DERIVING",
        codes::GROWING_TYPE => "GROWING TYPE",
        codes::INFINITE_TYPE => "INFINITE TYPE",
        codes::REDUNDANT_PATTERN => "REDUNDANT PATTERN",
        codes::MISSING_PATTERNS => "MISSING BRANCHES",
        codes::UNSAFE_PATTERN => "UNSAFE PATTERN",
        codes::BAD_MAIN_TYPE | codes::BAD_FLAGS | codes::BAD_MAIN | codes::ENTRY => "BAD MAIN",
        codes::UNSUPPORTED | codes::UNRESOLVED => "NOT SUPPORTED",
        _ => "TYPE MISMATCH",
    }
}

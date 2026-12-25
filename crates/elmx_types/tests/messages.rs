//! Every diagnostic text of `elmx_types` is built in `src/messages.rs` (plan E6, E6-D4), and
//! what explains a type mismatch in `src/mismatch.rs`: this
//! test reads the crate's other sources and fails on any `format!` and on any string literal
//! handed to `report`, `limit`, `error` or a `Diagnostic` constructor, or bound to a `msg`.
//!
//! The scan is lexical: comments are dropped and string literals reduced to a marker before
//! it looks. The allowlist, by name:
//! - `TYPE_DEPTH_MESSAGE`: a path, not a literal, so passing it is not flagged (it is shared
//!   with Names and stays in `elmx_base`);
//! - panics, asserts and debug output: a `format!` inside one of [`ALLOWED_MACROS`];
//! - test code: an item under `#[cfg(test)]`.

use std::path::{Path, PathBuf};

/// Macros whose arguments are not diagnostic text (panics, asserts, debug output).
const ALLOWED_MACROS: &[&str] = &[
    "panic!",
    "unreachable!",
    "todo!",
    "unimplemented!",
    "assert!",
    "assert_eq!",
    "assert_ne!",
    "debug_assert!",
    "debug_assert_eq!",
    "debug_assert_ne!",
    "eprintln!",
    "dbg!",
];

/// The calls whose message argument must come from `messages`.
const REPORTERS: &[&str] = &["report", "limit", "error", "internal", "with_label"];

/// Bindings that hold a message on its way to a reporter.
const MESSAGE_BINDINGS: &[&str] = &["msg", "message"];

#[test]
fn diagnostic_text_is_built_only_in_messages() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    assert!(files.len() > 5, "found only {files:?}");
    let mut found = Vec::new();
    for file in &files {
        if file.file_name().is_some_and(|n| n == "messages.rs" || n == "mismatch.rs") {
            continue;
        }
        let text = std::fs::read_to_string(file).unwrap();
        let name = file.strip_prefix(&src).unwrap().display().to_string();
        for (line, what) in violations(&text) {
            found.push(format!("{name}:{line}: {what}"));
        }
    }
    assert!(found.is_empty(), "diagnostic text outside messages.rs and mismatch.rs:\n{}", found.join("\n"));
}

#[test]
fn the_scan_sees_what_it_must() {
    let bad = "fn f() {\n    self.report(codes::X, at, \"a literal\");\n    \
               let m = format!(\"{x}\");\n    let msg = \"spent\";\n    \
               Diagnostic::limit(P, c, s,\n        \"two lines\");\n}\n";
    let lines: Vec<usize> = violations(bad).into_iter().map(|(l, _)| l).collect();
    assert_eq!(lines, [2, 3, 4, 5]);
    let good = "fn report(&mut self, msg: &str) {}\n// format!(\"in a comment\")\n\
                fn g() { assert!(x, \"{}\", format!(\"y\")); let s = \"format!(\"; \
                self.limit(c, at, elmx_base::TYPE_DEPTH_MESSAGE); }\n\
                #[cfg(test)]\nmod tests { fn t() { format!(\"z\"); } }\n";
    assert_eq!(violations(good), []);
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out.sort();
}

/// The violations in a source text: (line, what).
fn violations(text: &str) -> Vec<(usize, String)> {
    let code = without_tests(&strip(text));
    let b = code.as_bytes();
    let line = |i: usize| code[..i].matches('\n').count() + 1;
    let mut out = Vec::new();
    for (i, _) in code.match_indices("format!") {
        if starts_word(b, i) && !inside_allowed_macro(&code, i) {
            out.push((line(i), "`format!`".to_owned()));
        }
    }
    for name in REPORTERS {
        for (i, _) in code.match_indices(name) {
            let after = skip_space(b, i + name.len());
            if !starts_word(b, i) || b.get(after) != Some(&b'(') || preceded_by_fn(&code, i) {
                continue;
            }
            let end = closing(b, after);
            if code[after..end].contains('"') {
                out.push((line(i), format!("a string literal passed to `{name}`")));
            }
        }
    }
    for name in MESSAGE_BINDINGS {
        let pat = format!("let {name}");
        for (i, _) in code.match_indices(&pat) {
            let mut j = skip_space(b, i + pat.len());
            if b.get(j) != Some(&b'=') || !starts_word(b, i) {
                continue;
            }
            j = skip_space(b, j + 1);
            if b.get(j) == Some(&b'"') {
                out.push((line(i), format!("a string literal bound to `{name}`")));
            }
        }
    }
    out.sort();
    out
}

/// `text` with comments removed and every string or char literal's contents removed (`""`,
/// `' '`), newlines kept so lines still count.
fn strip(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        let rest = &text[i..];
        if rest.starts_with("//") {
            i += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            let end = rest.find("*/").map_or(rest.len(), |e| e + 2);
            out.extend(rest[..end].chars().filter(|&c| c == '\n'));
            i += end;
        } else if let Some(hashes) = raw_string_start(rest) {
            let open = 2 + hashes; // `r`, the hashes, `"`
            let close = format!("\"{}", "#".repeat(hashes));
            let end = rest[open..].find(&close).map_or(rest.len(), |e| open + e + close.len());
            out.extend(rest[..end].chars().filter(|&c| c == '\n'));
            out.push_str("\"\"");
            i += end;
        } else if b[i] == b'"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            out.extend(text[i..j.min(b.len())].chars().filter(|&c| c == '\n'));
            out.push_str("\"\"");
            i = j + 1;
        } else if b[i] == b'\'' && char_literal_len(rest).is_some() {
            out.push_str("' '");
            i += char_literal_len(rest).unwrap();
        } else {
            let c = rest.chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// The number of `#`s of a raw string starting `text` (`r"`, `r#"`, …).
fn raw_string_start(text: &str) -> Option<usize> {
    let rest = text.strip_prefix('r')?;
    let hashes = rest.bytes().take_while(|&c| c == b'#').count();
    (rest.as_bytes().get(hashes) == Some(&b'"')).then_some(hashes)
}

/// The length of a char literal starting `text`, or `None` for a lifetime.
fn char_literal_len(text: &str) -> Option<usize> {
    let rest = &text[1..];
    if let Some(esc) = rest.strip_prefix('\\') {
        let end = esc.find('\'')?;
        return Some(end + 3);
    }
    let c = rest.chars().next()?;
    (rest[c.len_utf8()..].starts_with('\'')).then_some(c.len_utf8() + 2)
}

/// `code` without the items under `#[cfg(test)]`.
fn without_tests(code: &str) -> String {
    let mut out = String::new();
    let mut rest = code;
    while let Some(at) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let Some(open) = after.find(['{', ';']) else { break };
        let end =
            if after.as_bytes()[open] == b';' { open + 1 } else { closing(after.as_bytes(), open) };
        out.extend(after[..end].chars().filter(|&c| c == '\n'));
        rest = &after[end.min(after.len())..];
    }
    out.push_str(rest);
    out
}

/// The index just past the bracket closing the one at `open` (string contents are already
/// stripped, so brackets inside literals do not count).
fn closing(b: &[u8], open: usize) -> usize {
    let mut depth = 0i32;
    for (k, &c) in b.iter().enumerate().skip(open) {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
    }
    b.len()
}

fn starts_word(b: &[u8], i: usize) -> bool {
    i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')
}

fn skip_space(b: &[u8], mut i: usize) -> usize {
    while b.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    i
}

fn preceded_by_fn(code: &str, i: usize) -> bool {
    code[..i].trim_end().ends_with("fn")
}

/// Whether position `i` lies inside the parentheses of one of [`ALLOWED_MACROS`].
fn inside_allowed_macro(code: &str, i: usize) -> bool {
    let b = code.as_bytes();
    ALLOWED_MACROS.iter().any(|m| {
        code[..i].match_indices(m).any(|(s, _)| {
            let open = skip_space(b, s + m.len());
            starts_word(b, s) && b.get(open) == Some(&b'(') && open < i && closing(b, open) > i
        })
    })
}

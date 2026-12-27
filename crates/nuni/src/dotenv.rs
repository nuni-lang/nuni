//! The `.env` of a project: environment variables for the programs `run` and `test` start. Only
//! nuni reads it, so a program that is built and put elsewhere has those of its surroundings.

use std::path::Path;
use std::process::Command;

pub(super) const FILE: &str = ".env";

/// Gives `program` what the `.env` in `dir` sets and the environment does not.
pub(super) fn give(program: &mut Command, dir: &Path) -> Result<(), String> {
    let path = dir.join(FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let set = variables(&text).map_err(|(line, why)| format!("{}:{line}: {why}", path.display()))?;
    program.envs(set.into_iter().filter(|(name, _)| std::env::var_os(name).is_none()));
    Ok(())
}

/// `NAME=value` on each line, perhaps after `export`. A value in `'` is as it is written, and one in
/// `"` has `\n`, `\r`, `\t`, `\"`, `\\` and `\$`; both may go over lines. One without goes to the
/// end of the line or to a `#` after a space. Nothing in a value stands for another variable. The
/// last of a name counts. Or which line is wrong, and how: never what is in it, which may be secret.
fn variables(text: &str) -> Result<Vec<(String, String)>, (usize, &'static str)> {
    let mut found = Vec::new();
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    loop {
        rest = rest.trim_start();
        let line = 1 + text[..text.len() - rest.len()].matches('\n').count();
        if rest.is_empty() {
            return Ok(found);
        }
        if rest.starts_with('#') {
            rest = after_line(rest).1;
            continue;
        }
        if let Some(more) = rest.strip_prefix("export")
            && more.starts_with([' ', '\t'])
        {
            rest = more.trim_start_matches([' ', '\t']);
        }
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || "_.-".contains(c)));
        let (name, more) = rest.split_at(end.unwrap_or(rest.len()));
        let value = more.trim_start_matches([' ', '\t']).strip_prefix('=');
        let Some(value) = value.filter(|_| !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()))
        else {
            return Err((line, "expected NAME=value"));
        };
        let value = value.trim_start_matches([' ', '\t']);
        let value = if let Some(quote @ ('"' | '\'')) = value.chars().next() {
            let (value, more) = quoted(&value[1..], quote).ok_or((line, "the quote is not closed"))?;
            let (left, more) = after_line(more);
            if !left.trim_start().is_empty() && !left.trim_start().starts_with('#') {
                return Err((line, "expected the end of the line after the quote"));
            }
            rest = more;
            value
        } else {
            let (value, more) = after_line(value);
            rest = more;
            let comment = value.match_indices('#').map(|(at, _)| at);
            let end = comment.into_iter().find(|&at| at == 0 || value[..at].ends_with([' ', '\t']));
            value[..end.unwrap_or(value.len())].trim_end().to_owned()
        };
        if value.contains('\0') {
            return Err((line, "a value cannot have a zero byte"));
        }
        found.push((name.to_owned(), value));
    }
}

/// The rest of the line, and what comes after it.
fn after_line(text: &str) -> (&str, &str) {
    text.split_once('\n').unwrap_or((text, ""))
}

/// The value up to its closing `quote`, and what comes after that.
fn quoted(text: &str, quote: char) -> Option<(String, &str)> {
    let mut value = String::new();
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        if c == quote {
            return Some((value.replace("\r\n", "\n"), &text[at + 1..]));
        }
        if c != '\\' || quote == '\'' {
            value.push(c);
            continue;
        }
        match chars.next()?.1 {
            'n' => value.push('\n'),
            'r' => value.push('\r'),
            't' => value.push('\t'),
            c @ ('"' | '\\' | '$') => value.push(c),
            other => value.extend(['\\', other]),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::variables;

    #[test]
    fn what_each_line_sets() {
        for (text, want) in [
            ("", vec![]),
            ("A=1", vec![("A", "1")]),
            ("\u{feff}A=1\r\n\r\n  B = two words \r\n", vec![("A", "1"), ("B", "two words")]),
            ("# no\nexport A=1 # yes\nexported=2", vec![("A", "1"), ("exported", "2")]),
            ("A=\nB=\"\"\nC=''\nD=#x\nE=a#b", vec![("A", ""), ("B", ""), ("C", ""), ("D", ""), ("E", "a#b")]),
            ("U=postgres://a:b@c/d?e=f&g=$H", vec![("U", "postgres://a:b@c/d?e=f&g=$H")]),
            (r#"A="a\n\"\\\$\d # b" # c"#, vec![("A", "a\n\"\\$\\d # b")]),
            (r"A='a\n # $b'", vec![("A", r"a\n # $b")]),
            ("K=\"one\ntwo\"\nL='\r\nx'\nM=1", vec![("K", "one\ntwo"), ("L", "\nx"), ("M", "1")]),
            ("A=it's\nB=2", vec![("A", "it's"), ("B", "2")]),
            ("A=1\nA=2", vec![("A", "1"), ("A", "2")]),
        ] {
            let want = want.iter().map(|&(n, v)| (n.to_owned(), v.to_owned())).collect();
            assert_eq!(variables(text), Ok(want), "{text:?}");
        }
    }

    #[test]
    fn which_line_is_wrong() {
        for (text, line) in [
            ("A", 1),
            ("A=1\n\n# x\nB", 4),
            ("=1", 1),
            ("1A=1", 1),
            ("A B=1", 1),
            ("A=1\nB=\"x\nC=1", 2),
            ("A=\"x\ny\"\nB='x' y", 3),
            ("é=1", 1),
        ] {
            assert_eq!(variables(text).map_err(|(line, _)| line), Err(line), "{text:?}");
        }
    }
}

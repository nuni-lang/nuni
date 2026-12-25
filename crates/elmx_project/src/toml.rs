//! The TOML a manifest uses (TOML 1.0, a subset): comments, `[table]` headers, and
//! `key = value` lines whose value is a basic or literal string, an array (which may span
//! lines), an inline table, or another scalar (a number, a boolean, a date) read only for its
//! extent. Keys are bare or quoted. A byte order mark may open the text. Anything else is an
//! error naming its line.

/// A value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    String(String),
    Array(Vec<Value>),
    Table(Vec<(String, Value)>),
    /// A number, a boolean or a date: no manifest key takes one, so it is not decoded.
    Other,
}

/// One `key = value` line, with its table and line number (from 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) table: String,
    pub(crate) key: String,
    pub(crate) value: Value,
    pub(crate) line: usize,
    /// Where the value is in the text, in bytes.
    pub(crate) at: std::ops::Range<usize>,
}

/// Every entry of `text`, in order. A key given twice in one table is an error.
pub(crate) fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let start = if text.starts_with('\u{feff}') { '\u{feff}'.len_utf8() } else { 0 };
    let mut r = Reader { bytes: text.as_bytes(), at: start, line: 1 };
    let mut table = String::new();
    let mut entries: Vec<Entry> = Vec::new();
    loop {
        r.skip_blank();
        let Some(b) = r.peek() else { return Ok(entries) };
        let line = r.line;
        if b == b'[' {
            r.at += 1;
            r.skip_spaces();
            table = r.key()?;
            r.skip_spaces();
            r.expect(b']')?;
        } else {
            let key = r.key()?;
            r.skip_spaces();
            r.expect(b'=')?;
            r.skip_spaces();
            let from = r.at;
            let value = r.value()?;
            let at = from..r.at;
            if entries.iter().any(|e| e.table == table && e.key == key) {
                return Err(format!("line {line}: `{key}` is given twice"));
            }
            entries.push(Entry { table: table.clone(), key, value, line, at });
        }
        r.end_line()?;
    }
}

/// `text` as a basic string.
pub(crate) fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    line: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn error(&self, what: &str) -> String {
        format!("line {}: {what}", self.line)
    }

    fn expect(&mut self, b: u8) -> Result<(), String> {
        if self.peek() == Some(b) {
            self.at += 1;
            Ok(())
        } else {
            Err(self.error(&format!("expected `{}`", b as char)))
        }
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.at += 1;
        }
    }

    /// Skips spaces, comments and line breaks.
    fn skip_blank(&mut self) {
        loop {
            self.skip_spaces();
            match self.peek() {
                Some(b'#') => self.skip_comment(),
                Some(b'\n') => {
                    self.at += 1;
                    self.line += 1;
                }
                Some(b'\r') if self.bytes.get(self.at + 1) == Some(&b'\n') => self.at += 1,
                _ => return,
            }
        }
    }

    fn skip_comment(&mut self) {
        while !matches!(self.peek(), None | Some(b'\n')) {
            self.at += 1;
        }
    }

    /// The rest of a line after a value or header: spaces and a comment only.
    fn end_line(&mut self) -> Result<(), String> {
        self.skip_spaces();
        if self.peek() == Some(b'#') {
            self.skip_comment();
        }
        if self.peek() == Some(b'\r') {
            self.at += 1;
        }
        match self.peek() {
            None | Some(b'\n') => Ok(()),
            Some(_) => Err(self.error("expected the end of the line")),
        }
    }

    fn key(&mut self) -> Result<String, String> {
        if matches!(self.peek(), Some(b'"' | b'\'')) {
            return self.string();
        }
        let start = self.at;
        while matches!(self.peek(), Some(b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-')) {
            self.at += 1;
        }
        if start == self.at {
            return Err(self.error("expected a key"));
        }
        Ok(String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned())
    }

    fn value(&mut self) -> Result<Value, String> {
        match self.peek() {
            Some(b'"' | b'\'') => self.string().map(Value::String),
            Some(b'[') => self.array().map(Value::Array),
            Some(b'{') => self.table().map(Value::Table),
            _ => self.other(),
        }
    }

    /// A scalar that is not a string: everything up to a space, a separator or a comment.
    fn other(&mut self) -> Result<Value, String> {
        let start = self.at;
        while !matches!(
            self.peek(),
            None | Some(b' ' | b'\t' | b'\r' | b'\n' | b',' | b']' | b'}' | b'#')
        ) {
            self.at += 1;
        }
        if start == self.at {
            return Err(self.error("expected a value"));
        }
        Ok(Value::Other)
    }

    fn array(&mut self) -> Result<Vec<Value>, String> {
        self.at += 1;
        let mut items = Vec::new();
        loop {
            self.skip_blank();
            if self.peek() == Some(b']') {
                self.at += 1;
                return Ok(items);
            }
            items.push(self.value()?);
            self.skip_blank();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {}
                _ => return Err(self.error("expected `,` or `]`")),
            }
        }
    }

    fn table(&mut self) -> Result<Vec<(String, Value)>, String> {
        self.at += 1;
        let mut fields = Vec::new();
        self.skip_spaces();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(fields);
        }
        loop {
            self.skip_spaces();
            let key = self.key()?;
            self.skip_spaces();
            self.expect(b'=')?;
            self.skip_spaces();
            fields.push((key, self.value()?));
            self.skip_spaces();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(fields);
                }
                _ => return Err(self.error("expected `,` or `}`")),
            }
        }
    }

    /// A basic string, `"…"` with the escapes `\" \\ \n \t \r \uXXXX \UXXXXXXXX`, or a
    /// literal one, `'…'`, taken as written.
    fn string(&mut self) -> Result<String, String> {
        if self.peek() == Some(b'\'') {
            return self.literal();
        }
        self.expect(b'"')?;
        let mut out = Vec::new();
        loop {
            let Some(b) = self.peek() else { return Err(self.error("unterminated string")) };
            self.at += 1;
            match b {
                b'"' => break,
                b'\n' => return Err(self.error("unterminated string")),
                b'\\' => {
                    let escape = self.peek().ok_or_else(|| self.error("unterminated string"))?;
                    self.at += 1;
                    match escape {
                        b'"' | b'\\' => out.push(escape),
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'u' | b'U' => {
                            let digits = if escape == b'u' { 4 } else { 8 };
                            let hex = self.bytes.get(self.at..self.at + digits);
                            let c = hex
                                .and_then(|h| std::str::from_utf8(h).ok())
                                .and_then(|h| u32::from_str_radix(h, 16).ok())
                                .and_then(char::from_u32)
                                .ok_or_else(|| self.error("invalid unicode escape"))?;
                            self.at += digits;
                            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        _ => return Err(self.error("invalid escape")),
                    }
                }
                _ => out.push(b),
            }
        }
        self.utf8(out)
    }

    fn literal(&mut self) -> Result<String, String> {
        self.at += 1;
        let start = self.at;
        loop {
            match self.peek() {
                None | Some(b'\n') => return Err(self.error("unterminated string")),
                Some(b'\'') => break,
                Some(_) => self.at += 1,
            }
        }
        self.at += 1;
        self.utf8(self.bytes[start..self.at - 1].to_vec())
    }

    fn utf8(&self, bytes: Vec<u8>) -> Result<String, String> {
        String::from_utf8(bytes).map_err(|_| self.error("a string is not UTF-8"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(table: &str, key: &str, value: Value, line: usize) -> Entry {
        Entry { table: table.into(), key: key.into(), value, line, at: 0..0 }
    }

    /// The entries of `text`, but for where they are.
    fn entries(text: &str) -> Vec<Entry> {
        parse(text).unwrap().into_iter().map(|e| Entry { at: 0..0, ..e }).collect()
    }

    #[test]
    fn says_where_a_value_is() {
        let text = "\u{feff}[a]\nk = { x = 'y' } # why\n";
        assert_eq!(&text[parse(text).unwrap()[0].at.clone()], "{ x = 'y' }");
        let odd = "a\"b\\c\n";
        assert_eq!(entries(&format!("k = {}", quote(odd)))[0].value, Value::String(odd.into()));
    }

    #[test]
    fn reads_tables_strings_arrays_and_inline_tables() {
        let text = "# a manifest\n[project]\nname = \"me/app\" # trailing\nexposed = [\n  \"A\",\n  \"B\", # one\n]\n\n[dependencies]\n\"me/x\" = { path = \"../x\" }\n";
        assert_eq!(
            entries(text),
            [
                entry("project", "name", Value::String("me/app".into()), 3),
                entry(
                    "project",
                    "exposed",
                    Value::Array(vec![Value::String("A".into()), Value::String("B".into())]),
                    4
                ),
                entry(
                    "dependencies",
                    "me/x",
                    Value::Table(vec![("path".into(), Value::String("../x".into()))]),
                    10
                ),
            ]
        );
    }

    #[test]
    fn reads_literal_strings_and_other_values() {
        let text =
            "'k' = 'a\\b\"'\nn = [1, true, 'x', [2.5]] # c\nt = { a = 1979-05-27, b = \"s\" }\n";
        let values: Vec<Value> = parse(text).unwrap().into_iter().map(|e| e.value).collect();
        assert_eq!(
            values,
            [
                Value::String("a\\b\"".into()),
                Value::Array(vec![
                    Value::Other,
                    Value::Other,
                    Value::String("x".into()),
                    Value::Array(vec![Value::Other])
                ]),
                Value::Table(vec![
                    ("a".into(), Value::Other),
                    ("b".into(), Value::String("s".into()))
                ]),
            ]
        );
        assert_eq!(parse("\u{feff}k = 'v'\n").unwrap()[0].key, "k");
    }

    #[test]
    fn decodes_escapes() {
        let text = "k = \"a\\\"b\\\\c\\n\\u00e9\\U0001F600\"\r\n";
        assert_eq!(parse(text).unwrap()[0].value, Value::String("a\"b\\c\né😀".into()));
    }

    #[test]
    fn names_the_line_of_an_error() {
        for (text, error) in [
            ("[project]\nname = \n", "line 2: expected a value"),
            ("k = 'a\nb'\n", "line 1: unterminated string"),
            ("k = \"a\" x\n", "line 1: expected the end of the line"),
            ("k = \"a\nb\"\n", "line 1: unterminated string"),
            ("\n\nk = [\"a\" \"b\"]\n", "line 3: expected `,` or `]`"),
            ("k = \"a\"\nk = \"b\"\n", "line 2: `k` is given twice"),
            ("k = \"\\q\"\n", "line 1: invalid escape"),
            ("= \"a\"\n", "line 1: expected a key"),
        ] {
            assert_eq!(parse(text).unwrap_err(), error, "{text:?}");
        }
    }
}

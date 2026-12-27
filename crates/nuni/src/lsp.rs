//! Language Server Protocol over stdio. Every question gets a fresh check of the open texts.

mod names;
mod project;
mod query;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{self, BufRead, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

use nuni_base::{ByteRange, DiagKind, Diagnostic, LineIndex, codes};
use nuni_driver::{ModuleOutcome, Retain};
use nuni_project::json::{self, Value};
use nuni_syntax::dump::json_str as quote;
use project::Loaded;

pub(super) fn command(args: &[&str]) -> Result<ExitCode, String> {
    if !matches!(args, [] | ["--stdio"]) {
        return Err("lsp: takes no arguments and talks over standard input and output".into());
    }
    nuni_base::on_big_stack(serve).map_err(|e| format!("lsp: {e}"))
}

fn serve() -> io::Result<ExitCode> {
    let (send, messages) = mpsc::sync_channel(64);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        while let Some(message) = read(&mut input) {
            if send.send(message).is_err() {
                break;
            }
        }
    });
    let mut server = Server::default();
    let mut checked = None;
    loop {
        // Drain edits that arrived during a check before publishing its results.
        let message = if let Ok(m) = messages.try_recv() {
            m
        } else if server.changed && !server.shutdown {
            if let Ok(m) = messages.recv_timeout(Duration::from_millis(2)) {
                m
            } else {
                server.changed = false;
                checked = catch_unwind(|| server.check()).ok();
                continue;
            }
        } else {
            if let Some(found) = checked.take() {
                server.publish(found)?;
            }
            let Ok(m) = messages.recv() else { return Ok(ExitCode::FAILURE) };
            m
        };
        let Some(method) = message.at("method").as_str() else { continue };
        if method == "exit" {
            return Ok(ExitCode::from(u8::from(!server.shutdown)));
        }
        let reply = catch_unwind(AssertUnwindSafe(|| server.take(method, message.at("params"))));
        let id = match message.at("id") {
            Value::String(s) => quote(s),
            Value::Number(s) => s.parse::<i64>().map_or("null".into(), |i| i.to_string()),
            _ => continue,
        };
        let body = match reply {
            Ok(Ok(result)) => format!(r#""result":{result}"#),
            Ok(Err((code, why))) => error(code, why),
            Err(_) => error(-32603, "nuni could not answer this request"),
        };
        write(&format!(r#"{{"jsonrpc":"2.0","id":{id},{body}}}"#))?;
    }
}

fn error(code: i32, why: &str) -> String {
    format!(r#""error":{{"code":{code},"message":{}}}"#, quote(why))
}

fn read(input: &mut impl BufRead) -> Option<Value> {
    loop {
        let mut length = None;
        loop {
            let mut line = Vec::new();
            if input.take(8192).read_until(b'\n', &mut line).ok()? == 0 {
                return None;
            }
            let line = String::from_utf8_lossy(&line);
            if line.trim().is_empty() && length.is_some() {
                break;
            }
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse::<u64>().ok();
            }
        }
        let length = length?;
        let mut body = Vec::new();
        let mut frame = input.take(length);
        if length > 64 << 20 {
            io::copy(&mut frame, &mut io::sink()).ok()?;
            continue;
        }
        frame.read_to_end(&mut body).ok()?;
        if let Ok(text) = std::str::from_utf8(&body)
            && let Ok(value) = json::parse(text)
        {
            return Some(value);
        }
    }
}

fn write(body: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    write!(out, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    out.flush()
}

trait Json {
    fn at(&self, key: &str) -> &Value;
    fn number(&self) -> Option<u32>;
}

impl Json for Value {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&Value::Null)
    }
    fn number(&self) -> Option<u32> {
        if let Value::Number(s) = self { s.parse().ok() } else { None }
    }
}

type Reply = Result<String, (i32, &'static str)>;
type Diagnostics = BTreeMap<PathBuf, Vec<String>>;

struct Document {
    text: String,
    version: Option<u32>,
}

#[derive(Default)]
struct Server {
    open: BTreeMap<PathBuf, Document>,
    marked: BTreeSet<PathBuf>,
    encoding: Encoding,
    changed: bool,
    shutdown: bool,
}

impl Server {
    fn take(&mut self, method: &str, p: &Value) -> Reply {
        let doc = p.at("textDocument");
        let path = doc.at("uri").as_str().and_then(path_of);
        let version = doc.at("version").number();
        match (method, path) {
            ("initialize", _) => {
                let offered = p.at("capabilities").at("general").at("positionEncodings");
                self.encoding.utf8 = offered
                    .as_array()
                    .unwrap_or_default()
                    .iter()
                    .any(|s| s.as_str() == Some("utf-8"));
                let encoding = if self.encoding.utf8 { "utf-8" } else { "utf-16" };
                Ok(format!(
                    r#"{{"capabilities":{{"positionEncoding":"{encoding}",
                    "textDocumentSync":{{"openClose":true,"change":1,"save":true}},
                    "documentFormattingProvider":true,"codeActionProvider":true,
                    "hoverProvider":true,"definitionProvider":true,"referencesProvider":true,
                    "renameProvider":true,"documentSymbolProvider":true,
                    "completionProvider":{{"triggerCharacters":["."]}}}},"serverInfo":{{"name":"nuni"}}}}"#
                ))
            }
            ("shutdown", _) => {
                self.shutdown = true;
                Ok("null".into())
            }
            ("textDocument/didOpen" | "textDocument/didChange", Some(path)) => {
                let change = p.at("contentChanges").as_array().and_then(|a| a.last());
                let text = if method == "textDocument/didOpen" {
                    doc.at("text").as_str()
                } else {
                    change.filter(|c| c.get("range").is_none()).and_then(|c| c.at("text").as_str())
                };
                if let Some(text) = text {
                    if method == "textDocument/didChange"
                        && let Some(previous) = self.open.get(&path).and_then(|doc| doc.version)
                        && version.is_some_and(|v| v < previous)
                    {
                        return Ok("null".into());
                    }
                    self.open.insert(path, Document { text: text.to_owned(), version });
                    self.changed = true;
                }
                Ok("null".into())
            }
            ("textDocument/didClose", Some(path)) => {
                self.open.remove(&path);
                self.changed = true;
                Ok("null".into())
            }
            ("textDocument/didSave" | "workspace/didChangeWatchedFiles", _) => {
                self.changed = true;
                Ok("null".into())
            }
            ("textDocument/formatting", Some(path)) => {
                let edit = self.open.get(&path).and_then(|doc| {
                    let new = super::format::replacement(&path, &doc.text)?;
                    let src = doc.text.as_bytes();
                    let range = self.encoding.range(
                        &LineIndex::new(src, &[]),
                        src,
                        ByteRange::new(0, src.len() as u32),
                    );
                    Some(edit(&range, &new))
                });
                Ok(array(edit))
            }
            (method, Some(path))
                if matches!(
                    method,
                    "textDocument/hover"
                        | "textDocument/definition"
                        | "textDocument/documentSymbol"
                        | "textDocument/references"
                        | "textDocument/rename"
                        | "textDocument/completion"
                        | "textDocument/codeAction"
                ) =>
            {
                self.query(method, &path, p)
            }
            _ => Err((-32601, "nuni does not answer this request")),
        }
    }

    fn check(&self) -> Diagnostics {
        let mut found = Diagnostics::new();
        let mut seen = BTreeSet::new();
        for path in self.open.keys() {
            found.entry(path.clone()).or_default();
            let dir = project::root(path);
            if let Some(dir) = dir
                && !seen.insert(dir)
            {
                continue;
            }
            match Loaded::load(path, &self.open) {
                Ok(loaded) => {
                    let result = loaded.check(Retain::InterfacesOnly);
                    for m in &result.modules {
                        if !loaded.own(m) || m.diagnostics.is_empty() && m.warnings.is_empty() {
                            continue;
                        }
                        let Some(file) = loaded.path(m) else { continue };
                        // That a module waits for another is news only to who looks at it.
                        let open = self.open.contains_key(&file);
                        let shown =
                            m.diagnostics.iter().filter(|d| open || d.code != codes::BLOCKED_BY);
                        let shown = shown.chain(m.warnings.iter().filter(|_| open));
                        let shown: Vec<String> =
                            shown.map(|d| self.encoding.diagnostic(m, d)).collect();
                        if !shown.is_empty() {
                            let there = found.entry(file).or_default();
                            // Two projects that are open can have it both.
                            let new = shown.into_iter().filter(|d| !there.contains(d));
                            let new: Vec<String> = new.collect();
                            there.extend(new);
                        }
                    }
                }
                // Its own project is not the reader's.
                Err(_) if project::dependency(path) => {}
                Err(why) => {
                    let file =
                        dir.map_or_else(|| path.clone(), |d| d.join(nuni_project::manifest::FILE));
                    let range = range((0, 0), (0, 0));
                    found.entry(file).or_default().push(format!(
                        r#"{{"range":{range},"severity":1,"source":"nuni","message":{}}}"#,
                        quote(&why)
                    ));
                }
            }
        }
        found
    }

    fn publish(&mut self, mut found: Diagnostics) -> io::Result<()> {
        for path in std::mem::take(&mut self.marked) {
            found.entry(path).or_default();
        }
        for (path, diagnostics) in found {
            let version = self
                .open
                .get(&path)
                .and_then(|d| d.version)
                .map(|v| format!(r#","version":{v}"#))
                .unwrap_or_default();
            write(&format!(
                r#"{{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{{"uri":{}{version},"diagnostics":[{}]}}}}"#,
                quote(&uri_of(&path)),
                diagnostics.join(",")
            ))?;
            if !diagnostics.is_empty() {
                self.marked.insert(path);
            }
        }
        Ok(())
    }
}

#[derive(Default, Clone, Copy)]
struct Encoding {
    utf8: bool,
}

impl Encoding {
    fn offset(self, text: &str, p: &Value) -> Option<u32> {
        let line = p.at("line").number()?;
        let col = p.at("character").number()? as usize;
        let mut lines = text.split('\n');
        let mut start = 0;
        for _ in 0..line {
            start += lines.next()?.len() + 1;
        }
        let s = lines.next()?.trim_end_matches('\r');
        let mut bytes = 0;
        let mut units = 0;
        for c in s.chars() {
            if units >= col {
                break;
            }
            units += if self.utf8 { c.len_utf8() } else { c.len_utf16() };
            bytes += c.len_utf8();
        }
        Some((start + bytes) as u32)
    }

    fn range(self, index: &LineIndex, src: &[u8], at: ByteRange) -> String {
        let pos = |offset: u32| {
            let offset = offset.min(src.len() as u32);
            let (line, col) = index.utf16_position(src, offset);
            if !self.utf8 {
                return (line, col);
            }
            let col = src[..offset as usize].iter().rev().take_while(|&&b| b != b'\n').count();
            (line, col as u32)
        };
        range(pos(at.start), pos(at.end))
    }

    fn place(self, m: &ModuleOutcome, at: ByteRange) -> String {
        self.range(&m.line_index, m.source.bytes(), at)
    }

    fn diagnostic(self, m: &ModuleOutcome, d: &Diagnostic) -> String {
        let range = self.place(m, ByteRange::new(d.primary.start, d.primary.end));
        // An editor shows what is of no use in gray.
        let severity = match d.kind {
            DiagKind::Warning => r#"4,"tags":[1]"#,
            DiagKind::Note => "3",
            DiagKind::Error | DiagKind::Limit | DiagKind::Internal => "1",
        };
        let mut message = d.message.clone();
        if let Some(e) = &d.explained {
            if e.above.starts_with(&message) {
                message.clear();
            } else {
                message.push_str("\n\n");
            }
            let _ = write!(message, "{}\n\n{}", e.above, e.below);
        }
        format!(
            r#"{{"range":{range},"severity":{severity},"source":"nuni","code":{},"message":{}}}"#,
            d.code.0,
            quote(message.trim_end())
        )
    }
}

fn array(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

fn edit(range: &str, new: &str) -> String {
    format!(r#"{{"range":{range},"newText":{}}}"#, quote(new))
}

fn range(start: (u32, u32), end: (u32, u32)) -> String {
    let position = |(line, character)| format!("{{\"line\":{line},\"character\":{character}}}");
    format!("{{\"start\":{},\"end\":{}}}", position(start), position(end))
}

/// The file a `file:` URI names.
fn path_of(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let path = uri.strip_prefix("file://")?;
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let [first, after @ ..] = rest {
        let escaped = (*first == b'%').then(|| after.get(..2)).flatten();
        let escaped = escaped.and_then(|d| std::str::from_utf8(d).ok());
        let escaped = escaped.and_then(|d| u8::from_str_radix(d, 16).ok());
        bytes.push(escaped.unwrap_or(*first));
        rest = if escaped.is_some() { &after[2..] } else { after };
    }
    let path = PathBuf::from(std::ffi::OsString::from_vec(bytes));
    path.is_absolute().then_some(path)
}

/// The URI of a file.
fn uri_of(path: &Path) -> String {
    let mut uri = "file://".to_owned();
    for &byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

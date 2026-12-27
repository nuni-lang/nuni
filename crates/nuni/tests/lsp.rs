//! Speak LSP to the binary, including edits that never reach disk.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Instant;

use nuni_project::json::{Value, parse};
use nuni_syntax::dump::json_str as quote;

struct Editor {
    child: Child,
    out: BufReader<ChildStdout>,
    dir: PathBuf,
}

fn uri(path: &Path) -> String {
    format!("file://{}", path.display()).replace(' ', "%20")
}

fn frame(body: &str) -> String {
    format!("Content-Length: {}\r\n\r\n{body}", body.len())
}

fn at<'a>(mut v: &'a Value, keys: &str) -> &'a Value {
    for k in keys.split('.') {
        v = if let Ok(i) = k.parse::<usize>() {
            &v.as_array().unwrap()[i]
        } else {
            v.get(k).unwrap_or_else(|| panic!("missing {k} in {v:?}"))
        };
    }
    v
}

fn string<'a>(v: &'a Value, keys: &str) -> &'a str {
    at(v, keys).as_str().unwrap()
}

fn pos(v: &Value, line: u32, col: u32) {
    assert_eq!(at(v, "line"), &Value::Number(line.to_string()));
    assert_eq!(at(v, "character"), &Value::Number(col.to_string()));
}

impl Editor {
    fn new(name: &str, utf8: bool) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("lsp {name} {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_nuni"))
            .arg("lsp")
            .env("XDG_CACHE_HOME", dir.join("cache"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let mut e = Self { child, out, dir };
        let params = if utf8 {
            r#"{"capabilities":{"general":{"positionEncodings":["utf-8","utf-16"]}}}"#
        } else {
            "{}"
        };
        let r = e.request("initialize", params);
        assert_eq!(
            string(&r, "result.capabilities.positionEncoding"),
            if utf8 { "utf-8" } else { "utf-16" }
        );
        e.notify("initialized", "{}");
        e
    }

    fn project(&self) -> (String, String) {
        let dir = self.dir.join("src");
        fs::create_dir(&dir).unwrap();
        fs::write(self.dir.join("nuni.toml"), "[project]\nname = \"app\"\n").unwrap();
        fs::write(dir.join("A.nuni"), A).unwrap();
        fs::write(dir.join("B.nuni"), B).unwrap();
        (uri(&dir.join("A.nuni")), uri(&dir.join("B.nuni")))
    }

    fn send(&mut self, data: &str) {
        self.child.stdin.as_mut().unwrap().write_all(data.as_bytes()).unwrap();
    }

    fn notify(&mut self, method: &str, params: &str) {
        self.send(&frame(&format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#)));
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.out.read_line(&mut line).unwrap();
        let len = line.strip_prefix("Content-Length: ").unwrap().trim().parse().unwrap();
        line.clear();
        self.out.read_line(&mut line).unwrap();
        assert_eq!(line, "\r\n");
        let mut bytes = vec![0; len];
        self.out.read_exact(&mut bytes).unwrap();
        parse(std::str::from_utf8(&bytes).unwrap()).unwrap()
    }

    fn request(&mut self, method: &str, params: &str) -> Value {
        self.send(&frame(&format!(
            r#"{{"jsonrpc":"2.0","id":"one","method":"{method}","params":{params}}}"#
        )));
        loop {
            let r = self.read();
            if r.get("id").is_some() {
                assert_eq!(string(&r, "id"), "one");
                return r;
            }
            assert_eq!(string(&r, "method"), "textDocument/publishDiagnostics");
        }
    }

    fn query(&mut self, uri: &str, method: &str, line: u32, col: u32, extra: &str) -> Value {
        let params = format!(
            r#"{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":{line},"character":{col}}}{extra}}}"#
        );
        self.request(&format!("textDocument/{method}"), &params)
    }

    fn open(&mut self, uri: &str, text: &str) {
        self.notify(
            "textDocument/didOpen",
            &format!(
                r#"{{"textDocument":{{"uri":"{uri}","languageId":"nuni","version":1,"text":{}}}}}"#,
                quote(text)
            ),
        );
    }

    fn change(&mut self, uri: &str, text: &str, version: u32) {
        self.send(&change(uri, text, version));
    }

    fn diagnostics(&mut self, uri: &str) -> Value {
        let r = self.read();
        assert_eq!(string(&r, "method"), "textDocument/publishDiagnostics");
        assert_eq!(string(&r, "params.uri"), uri);
        at(&r, "params").clone()
    }

    fn finish(&mut self) {
        assert_eq!(at(&self.request("shutdown", "null"), "result"), &Value::Null);
        self.notify("exit", "null");
        assert!(self.child.wait().unwrap().success());
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn change(uri: &str, text: &str, version: u32) -> String {
    frame(&format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":{{"uri":"{uri}","version":{version}}},"contentChanges":[{{"text":{}}}]}}}}"#,
        quote(text).replace('😊', r"\ud83d\ude0a")
    ))
}

const A: &str = "module A exposing (Thing(..), greet)
{-| Greetings. -}
{-| Say hello. -}
greet : String -> String
greet x = x

type Thing = Wrap String | Other

private = 42
";

const B: &str = r#"module B exposing (..)
import A as Lib exposing (greet, Thing(..))

val : Thing
val = Lib.Wrap (greet "😊")

use x = case x of
    Wrap y -> greet y
    Other -> ""

test = List.map Lib.greet ["a"]

foo : { size : Int, name : String } -> String
foo r = r.name
"#;

#[test]
fn project_edits_and_cycle() {
    let mut e = Editor::new("project", false);
    let (a, b) = e.project();
    e.open(&a, &A.replace("greet", "hello"));
    assert_eq!(at(&e.diagnostics(&a), "diagnostics"), &Value::Array(vec![]));
    assert!(string(&e.diagnostics(&b), "diagnostics.0.message").contains("greet"));
    e.open(&b, &B.replace("greet", "hello"));
    for u in [&a, &b] {
        assert_eq!(at(&e.diagnostics(u), "diagnostics"), &Value::Array(vec![]));
    }
    e.notify("textDocument/didClose", &format!(r#"{{"textDocument":{{"uri":"{b}"}}}}"#));
    e.diagnostics(&a);
    assert!(string(&e.diagnostics(&b), "diagnostics.0.message").contains("greet"));
    e.change(&a, A, 2);
    e.diagnostics(&a);
    assert!(at(&e.diagnostics(&b), "diagnostics").as_array().unwrap().is_empty());
    e.change(
        &a,
        &A.replace("greet x = x", "greet x = use Other")
            .replace("{-| Say hello. -}", "import B exposing (use)"),
        3,
    );
    let d = e.diagnostics(&a);
    assert!(string(&d, "diagnostics.0.message").contains("import cycle"), "{d:?}");
    assert!(string(&e.diagnostics(&b), "diagnostics.0.message").contains("import cycle"));
    e.change(&a, A, 4);
    for file in [&a, &b] {
        assert!(at(&e.diagnostics(file), "diagnostics").as_array().unwrap().is_empty());
    }
    e.finish();
}

#[test]
fn navigation_and_rename() {
    let mut e = Editor::new("names", false);
    let (a, b) = e.project();
    e.open(&b, B);
    e.diagnostics(&b);
    for (line, col, u, row, start) in [
        (1, 7, &a, 0, 7),
        (3, 7, &a, 6, 5),
        (4, 8, &a, 0, 7),
        (4, 12, &a, 6, 13),
        (4, 18, &a, 4, 0),
        (7, 5, &a, 6, 13),
        (7, 20, &b, 7, 9),
        (10, 21, &a, 4, 0),
        (13, 8, &b, 13, 4),
    ] {
        let r = e.query(&b, "definition", line, col, "");
        assert_eq!(string(&r, "result.uri"), u);
        pos(at(&r, "result.range.start"), row, start);
    }
    let h = e.query(&b, "hover", 4, 18, "");
    let value = string(&h, "result.contents.value");
    assert!(value.contains("String -> String") && value.contains("Say hello."), "{h:?}");
    let expr = e.query(&b, "hover", 4, 24, "");
    assert!(string(&expr, "result.contents.value").contains("String"));
    let symbols = e.query(&b, "documentSymbol", 0, 0, "");
    assert_eq!(string(&symbols, "result.1.name"), "use");
    let refs = e.query(&b, "references", 7, 15, r#","context":{"includeDeclaration":true}"#);
    assert_eq!(at(&refs, "result").as_array().unwrap().len(), 7);
    let rename = e.query(&b, "rename", 7, 15, r#","newName":"welcome""#);
    let changes = at(&rename, "result.changes");
    assert_eq!(changes.get(&a).unwrap().as_array().unwrap().len(), 3);
    let edits = changes.get(&b).unwrap();
    assert_eq!(string(edits, "3.newText"), "welcome");
    pos(at(edits, "3.range.start"), 10, 20);
    for (line, col, new) in
        [(7, 15, "y"), (7, 15, "private"), (7, 15, "case"), (10, 14, "foo"), (7, 20, "greet")]
    {
        assert!(
            e.query(&b, "rename", line, col, &format!(r#","newName":"{new}""#))
                .get("error")
                .is_some(),
            "{new}"
        );
    }
    let ctor = e.query(&b, "rename", 7, 6, r#","newName":"Pack""#);
    assert_eq!(at(&ctor, "result.changes").get(&b).unwrap().as_array().unwrap().len(), 2);
    let union = e.query(&b, "rename", 3, 7, r#","newName":"Package""#);
    assert_eq!(at(&union, "result.changes").get(&a).unwrap().as_array().unwrap().len(), 2);
    let local = e.query(&b, "rename", 7, 20, r#","newName":"msg""#);
    assert_eq!(at(&local, "result.changes").get(&b).unwrap().as_array().unwrap().len(), 2);
    let cache = e.dir.join("cache/nuni/core/src/List.nuni");
    assert!(!cache.exists());
    let def = e.query(&b, "definition", 10, 14, "");
    assert_eq!(string(&def, "result.uri"), uri(&cache));
    assert!(cache.metadata().unwrap().permissions().readonly());
    assert_eq!(
        fs::read_to_string(&cache).unwrap(),
        include_str!("../../../library/core/src/List.nuni")
    );
    let core = uri(&cache);
    let source = fs::read_to_string(cache).unwrap();
    let line = source.lines().position(|s| s.starts_with("map :")).unwrap() as u32;
    e.open(&core, &source);
    let h = e.query(&core, "hover", line, 1, "");
    assert!(string(&h, "result.contents.value").contains("List a"));
    assert!(e.query(&core, "rename", line, 1, r#","newName":"maps""#).get("error").is_some());
    e.finish();
}

fn detail<'a>(r: &'a Value, label: &str) -> Option<&'a str> {
    let item = at(r, "result").as_array()?.iter().find(|i| string(i, "label") == label)?;
    Some(string(item, "detail"))
}

#[test]
fn completion_and_recovery() {
    let mut e = Editor::new("complete", false);
    let (_, b) = e.project();
    e.open(&b, &B.replace("r.name", "r."));
    let fields = e.query(&b, "completion", 13, 10, "");
    assert_eq!(detail(&fields, "name"), Some("String"));
    assert_eq!(detail(&fields, "size"), Some("Int"));
    let h = e.query(&b, "hover", 4, 18, "");
    assert!(string(&h, "result.contents.value").contains("Say hello."));
    e.change(&b, &B.replace("r.name", "(identity r)."), 2);
    let fields = e.query(&b, "completion", 13, 21, "");
    assert_eq!(detail(&fields, "size"), Some("Int"));
    e.change(&b, &B.replace("r.name", "Lib."), 3);
    let members = e.query(&b, "completion", 13, 12, "");
    assert_eq!(detail(&members, "greet"), Some("String -> String"));
    assert_eq!(detail(&members, "Wrap"), Some("String -> Thing"));
    assert_eq!(detail(&members, "private"), None);
    e.change(&b, &B.replace("r.name", ""), 4);
    let scope = e.query(&b, "completion", 13, 8, "");
    assert!(detail(&scope, "r").unwrap().contains("size : Int"));
    assert_eq!(detail(&scope, "y"), None);
    assert_eq!(detail(&scope, "val"), Some("Thing"));
    assert_eq!(detail(&scope, "greet"), Some("String -> String"));
    e.finish();
}

#[test]
fn unsaved_module_and_let_scope() {
    let mut e = Editor::new("new", false);
    e.project();
    let file = e.dir.join("src/C.nuni");
    let c = uri(&file);
    let source = "module C exposing (..)
import A exposing (greet)

message who =
    let
        say : String -> String
        say name = greet name
    in
    say who

other who = greet who
";
    e.open(&c, source);
    assert!(at(&e.diagnostics(&c), "diagnostics").as_array().unwrap().is_empty());
    let local = e.query(&c, "rename", 8, 5, r#","newName":"speak""#);
    let edits = at(&local, "result.changes").get(&c).unwrap();
    assert_eq!(edits.as_array().unwrap().len(), 3);
    let refs = e.query(&c, "references", 3, 9, r#","context":{"includeDeclaration":false}"#);
    assert_eq!(at(&refs, "result").as_array().unwrap().len(), 1);
    pos(at(&refs, "result.0.range.start"), 8, 8);
    let names = e.query(&c, "completion", 8, 6, "");
    assert_eq!(detail(&names, "say"), Some("String -> String"));
    assert_eq!(detail(&names, "name"), None);
    assert!(!file.exists());
    e.finish();
}

#[test]
fn standalone_format_fixes_and_encoding() {
    for utf8 in [false, true] {
        let mut e = Editor::new("alone", utf8);
        let u = uri(&e.dir.join("Solo.nuni"));
        let text = "hello = \"world\"\nmsg = \"😊\" ++ helo\n";
        e.send(&format!("bad header\r\n\r\n{}{}", frame("{"), frame(&"[".repeat(500))));
        e.open(&u, "broken = (");
        assert!(!at(&e.diagnostics(&u), "diagnostics").as_array().unwrap().is_empty());
        e.send(&(change(&u, "ok = 4", 2) + &change(&u, text, 3)));
        let d = e.diagnostics(&u);
        assert_eq!(at(&d, "version"), &Value::Number("3".into()));
        let col = if utf8 { 16 } else { 14 };
        pos(at(&d, "diagnostics.0.range.start"), 1, col);
        assert!(string(&d, "diagnostics.0.message").contains("hello"));
        let actions = e.query(
            &u,
            "codeAction",
            1,
            col,
            r#","range":{"start":{"line":1,"character":12},"end":{"line":1,"character":20}}"#,
        );
        let edits = at(&actions, "result.0.edit.changes").get(&u).unwrap();
        assert_eq!(string(edits, "0.newText"), "hello");
        pos(at(edits, "0.range.start"), 1, col);
        e.change(&u, &text.replace("helo", "hello"), 4);
        assert!(at(&e.diagnostics(&u), "diagnostics").as_array().unwrap().is_empty());
        let def = e.query(&u, "definition", 1, col + 1, "");
        pos(at(&def, "result.range.start"), 0, 0);
        e.change(&u, "import Dict\n\nhello = 1\n", 5);
        let d = e.diagnostics(&u);
        assert_eq!(at(&d, "diagnostics.0.severity"), &Value::Number("4".into()));
        let actions = e.query(&u, "codeAction", 0, 1, r#","range":{"start":{"line":0,"character":1},"end":{"line":0,"character":1}}"#);
        let edits = at(&actions, "result.0.edit.changes").get(&u).unwrap();
        assert_eq!(string(edits, "0.newText"), "");
        e.change(&u, "hello=42", 6);
        let formatted = e.query(&u, "formatting", 0, 0, "");
        assert!(string(&formatted, "result.0.newText").contains("hello ="));
        pos(at(&formatted, "result.0.range.end"), 0, 8);
        e.finish();
    }
}

#[test]
#[ignore = "measures edit to diagnostics over stdio"]
fn edit_latency() {
    for project in ["bench/compiler/nuni"] {
        let mut e = Editor::new("latency", false);
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(project)
            .join("src/Main.nuni")
            .canonicalize()
            .unwrap();
        let u = uri(&file);
        let text = fs::read_to_string(file).unwrap();
        e.open(&u, &text);
        e.diagnostics(&u);
        let mut times = Vec::new();
        for version in 2..=21 {
            let edit = if version % 2 == 0 {
                format!("{text}\nprobe = missingName\n")
            } else {
                text.clone()
            };
            let message = change(&u, &edit, version);
            let start = Instant::now();
            e.send(&message);
            let d = e.diagnostics(&u);
            times.push(start.elapsed());
            assert_eq!(at(&d, "diagnostics").as_array().unwrap().is_empty(), version % 2 == 1);
            assert_eq!(at(&d, "version"), &Value::Number(version.to_string()));
        }
        times.sort();
        eprintln!("{project} median {:?}, p95 {:?}", (times[9] + times[10]) / 2, times[18]);
        e.finish();
    }
}

#[test]
fn tests_and_what_they_are_written_with() {
    let mut e = Editor::new("tests", false);
    let (a, _) = e.project();
    fs::create_dir(e.dir.join("tests")).unwrap();
    // A test nobody has saved yet.
    let test = uri(&e.dir.join("tests/ATest.nuni"));
    let text = "module ATest exposing (hello)\n\nimport A\nimport Expect\nimport Test exposing (Test, test)\n\n\nhello : Test\nhello =\n    test \"hello\" (\\_ -> A.greet \"you\" |> Expect.equal 1)\n";
    e.open(&test, text);
    let d = e.diagnostics(&test);
    assert_eq!(at(&d, "diagnostics").as_array().unwrap().len(), 1);
    e.change(&test, &text.replace("equal 1", "equal \"you\""), 2);
    assert_eq!(at(&e.diagnostics(&test), "diagnostics").as_array().unwrap().len(), 0);
    // From a test to what it tests, and to the library, whose sources can be read as well.
    let r = e.query(&test, "definition", 9, 27, "");
    assert_eq!(string(&r, "result.uri"), a);
    let r = e.query(&test, "definition", 9, 49, "");
    let expect = string(&r, "result.uri").to_owned();
    assert!(expect.ends_with("/cache/nuni/test/src/Expect.nuni"), "{expect}");
    let path = expect.strip_prefix("file://").unwrap().replace("%20", " ");
    e.open(&expect, &fs::read_to_string(path).unwrap());
    let r = e.query(&expect, "documentSymbol", 0, 0, "");
    assert!(at(&r, "result").as_array().unwrap().len() > 3);
    e.finish();
}

#[test]
fn a_package_beside_the_project() {
    let mut e = Editor::new("beside", false);
    let (a, _) = e.project();
    let csv = e.dir.join("csv/src/Csv.nuni");
    fs::create_dir_all(csv.parent().unwrap()).unwrap();
    let source = "module Csv exposing (cell)\n\ncell = \"x\"\n";
    fs::write(&csv, source).unwrap();
    let manifest = "[project]\nname = \"me/csv\"\nexposed = [\"Csv\"]\n";
    fs::write(e.dir.join("csv/nuni.toml"), manifest).unwrap();
    let manifest = "[project]\nname = \"app\"\n\n[dependencies]\n\"me/csv\" = { path = \"csv\", modules = { Csv = \"Table\" } }\n";
    fs::write(e.dir.join("nuni.toml"), manifest).unwrap();
    let main = "module A exposing (..)\n\nimport Table\n\nx = Table.cell\n";
    fs::remove_file(e.dir.join("src/B.nuni")).unwrap();
    e.open(&a, main);
    assert_eq!(at(&e.diagnostics(&a), "diagnostics"), &Value::Array(vec![]));
    // By the name it has here, to the file it is in.
    let csv_uri = uri(&csv.canonicalize().unwrap());
    let r = e.query(&a, "definition", 4, 11, "");
    assert_eq!(string(&r, "result.uri"), csv_uri);
    let r = e.query(&a, "completion", 4, 10, "");
    assert!(format!("{r:?}").contains("cell"), "{r:?}");
    // What is typed there is seen here before it is saved.
    e.open(&csv_uri, &source.replace("\"x\"", "1 + \"x\""));
    let mut seen = [false, false];
    for _ in 0..2 {
        let r = e.read();
        let count = at(&r, "params.diagnostics").as_array().unwrap().len();
        match string(&r, "params.uri") {
            u if u == a => seen[0] = count == 1,
            u if u == csv_uri => seen[1] = count == 1,
            u => panic!("{u}"),
        }
    }
    assert_eq!(seen, [true, true]);
    e.finish();
}

#[test]
fn classes_and_instances() {
    let mut e = Editor::new("classes", false);
    let u = uri(&e.dir.join("Shapes.nuni"));
    let text = "module Shapes exposing (..)
{-| Shapes. -}

{-| Has an area. -}
class Shape a where
    area : a -> Float


type Square
    = Square Float
    deriving (Ord)


instance Shape Square where
    area (Square side) =
        side * side


total : Shape a => List a -> Float
total shapes =
    List.sum (List.map area shapes)
";
    e.open(&u, text);
    assert!(at(&e.diagnostics(&u), "diagnostics").as_array().unwrap().is_empty());
    // Where each is used, and where that leads.
    for (line, col, row, start) in [
        (13, 10, 4, 6),
        (13, 17, 8, 5),
        (14, 5, 5, 4),
        (18, 9, 4, 6),
        (20, 24, 5, 4),
    ] {
        let r = e.query(&u, "definition", line, col, "");
        assert_eq!(string(&r, "result.uri"), u, "{line}:{col}");
        pos(at(&r, "result.range.start"), row, start);
    }
    let ord = e.query(&u, "definition", 10, 15, "");
    assert!(string(&ord, "result.uri").ends_with("Basics.nuni"), "{ord:?}");
    let class = e.query(&u, "hover", 13, 10, "");
    let value = string(&class, "result.contents.value");
    assert!(value.contains("class Shape a") && value.contains("Has an area."), "{value}");
    let total = e.query(&u, "hover", 19, 1, "");
    let value = string(&total, "result.contents.value");
    assert!(value.contains("Shape a => List a -> Float"), "{value}");
    for (line, col, new, places) in [(20, 24, "size", 3), (4, 7, "Form", 3), (8, 6, "Box", 2)] {
        let r = e.query(&u, "rename", line, col, &format!(r#","newName":"{new}""#));
        let edits = at(&r, "result.changes").get(&u).unwrap_or_else(|| panic!("{new}: {r:?}"));
        assert_eq!(edits.as_array().unwrap().len(), places, "{new}");
    }
    e.finish();
}

/// A variable that is a field's value by its name alone can get another; the field keeps its own.
#[test]
fn renaming_leaves_short_fields() {
    let mut e = Editor::new("short-fields", false);
    let (u, other) = e.project();
    e.open(&other, "module B exposing (..)\n\nx =\n    1\n");
    e.diagnostics(&other);
    e.open(&u, "module A exposing (..)\n\nf name =\n    { name, both = [ name ] }\n\n\ng =\n    (f 1).name\n");
    e.diagnostics(&u);
    let r = e.query(&u, "rename", 2, 3, r#","newName":"title""#);
    let edits = at(&r, "result.changes").get(&u).unwrap_or_else(|| panic!("{r:?}"));
    let texts: Vec<_> = (0..3).map(|i| string(edits, &format!("{i}.newText")).to_owned()).collect();
    assert_eq!(texts, ["title", "name = title", "title"]);
    e.finish();
}

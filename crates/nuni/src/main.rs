//! The nuni command-line tool.
//!
//! ```text
//! nuni dump tokens <file> [--json]   every token: kind, byte range, text
//! nuni dump cst <file> [--json]      the syntax tree: kind and token range, indented
//! nuni dump types <file> [--json]    `name : type` for every top-level definition
//! nuni check <dir>                   check the Elm project in <dir> (its elm.json)
//! ```
//!
//! `dump` treats the file as the single module of an application, named after its header
//! (or `Main`). Exit codes: 0 success, 1 the checked code has errors, 2 usage or IO errors.

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use nuni_base::{DiagKind, Diagnostic, LineIndex};
use nuni_driver::{
    ModuleOutcome, ModuleSource, Options, Package, Project, ProjectResult, Retain, Verdict, check,
};
use nuni_syntax::{SyntaxTree, TokenKind};

const USAGE: &str = "usage:
  nuni dump tokens <file> [--json]
  nuni dump cst <file> [--json]
  nuni dump types <file> [--json]
  nuni check <dir>
  nuni --help";

const HELP: &str = "nuni: an Elm-syntax compiler frontend (milestone 2: the full syntax; names and
types cover only literals, variables, lambdas and calls so far).

COMMANDS
  nuni dump tokens <file> [--json]
      Every token of the file, trivia included, in order. Their byte ranges tile the
      file, so the bytes they cover reproduce it exactly; the text column shows
      invalid UTF-8 as U+FFFD.
      text:  one line per token: KIND, then the byte range START..END, then the text
             as a quoted, escaped string. Example: `LowerName      0..1 \"x\"`
      json:  [{\"kind\": KIND, \"start\": N, \"end\": N, \"text\": STRING}, ...]

  nuni dump cst <file> [--json]
      The lossless syntax tree. Each node covers a half-open range of token indices
      FIRST..END (see `dump tokens`) and owns the trivia before its first token.
      text:  one line per node, indented two spaces per level: KIND FIRST..END
      json:  {\"kind\": KIND, \"first_token\": N, \"end_token\": N, \"children\": [...]}

  nuni dump types <file> [--json]
      The inferred type of every top-level definition, in source order, written as
      Elm writes types: variables a, b, ... in order of appearance, constrained ones
      number, comparable, appendable, compappend (then number1, ...), annotation
      variables under their written names. `?` stands for the type of a part that has
      an error or uses syntax the type checker does not cover yet (operators, `if`,
      `case`, records, ...); a type larger than 100,000 nodes ends in `…`.
      text:  `name : type`, one per line
      json:  [{\"name\": STRING, \"type\": STRING}, ...]

  nuni check <dir>
      Checks the Elm application or package whose elm.json is in <dir>. Prints
      `Module: ok` or `Module: rejected (PHASE)`, `limit`, `blocked`, ... per module,
      and every diagnostic on stderr as `FILE:LINE:COLUMN: KIND [PHASE CODE]: MESSAGE`.

`dump` treats the file as a standalone module, named after its header or `Main` if it
has none (as Elm allows for a file outside the source directories; `check` requires a
header). `--json` may come before or after <file>. Diagnostics go to stderr: `dump tokens`
and `dump cst` report only syntax diagnostics, `dump types` and `check` all of them.

LIMITS
  A syntax tree deeper than 512 nodes, or a type nested more than 10,000 levels, gives a
  `limit` diagnostic instead of a verdict (elm 0.19.1 has no such limits).

EXIT CODES
  0  success (for check: every module accepted; dump exits 0 even when the file has
     errors, which it reports on stderr)
  1  check found a rejected module
  2  usage or input errors";

/// Escapes a string as a JSON string literal.
fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn kind_name(k: TokenKind) -> String {
    format!("{k:?}")
}

/// The module name written in a file's header, or `Main`.
fn header_module_name(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("module ")
            && let Some(name) = rest.split_whitespace().next()
        {
            return name.to_owned();
        }
    }
    "Main".to_owned()
}

fn single_module(path: &Path) -> Result<ProjectResult, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = header_module_name(&bytes);
    let project = Project {
        packages: vec![Package {
            name: "app".into(),
            modules: vec![ModuleSource { name, bytes, in_source_dir: false }],
            ..Package::default()
        }],
        root: 0,
    };
    Ok(check(&project, &Options { retain: Retain::TypedIr, ..Options::default() }))
}

fn dump_tokens(m: &ModuleOutcome, tree: &SyntaxTree, json: bool) -> String {
    let src = m.source.bytes();
    let mut out = String::new();
    if json {
        out.push('[');
    }
    for i in 0..tree.tokens.len() {
        let (s, e) = tree.tokens.range(i as u32);
        let text = String::from_utf8_lossy(&src[s as usize..e as usize]);
        if json {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"kind\":{},\"start\":{s},\"end\":{e},\"text\":{}}}",
                json_str(&kind_name(tree.tokens.kind[i])),
                json_str(&text)
            );
        } else {
            let _ = writeln!(out, "{:<14} {s}..{e} {:?}", kind_name(tree.tokens.kind[i]), text);
        }
    }
    if json {
        out.push_str("]\n");
    }
    out
}

fn dump_cst(tree: &SyntaxTree, json: bool) -> String {
    fn go(tree: &SyntaxTree, id: nuni_syntax::NodeId, depth: usize, json: bool, out: &mut String) {
        let n = tree.node(id);
        let children = tree.children(id);
        if json {
            let _ = write!(
                out,
                "{{\"kind\":\"{:?}\",\"first_token\":{},\"end_token\":{},\"children\":[",
                n.kind, n.first_token, n.end_token
            );
            for (i, c) in children.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                go(tree, *c, depth + 1, json, out);
            }
            out.push_str("]}");
        } else {
            let _ = writeln!(
                out,
                "{}{:?} {}..{}",
                "  ".repeat(depth),
                n.kind,
                n.first_token,
                n.end_token
            );
            for c in children {
                go(tree, c, depth + 1, json, out);
            }
        }
    }
    let mut out = String::new();
    go(tree, tree.root(), 0, json, &mut out);
    if json {
        out.push('\n');
    }
    out
}

fn dump_types(result: &ProjectResult, m: &ModuleOutcome, json: bool) -> String {
    let Some(typed) = &m.typed else { return if json { "[]\n".into() } else { String::new() } };
    let mut out = String::new();
    if json {
        out.push('[');
    }
    for (i, def) in typed.hir.defs.iter_enumerated() {
        let name = result.interner.resolve(def.name);
        let ty = nuni_ir::display_type(&typed.types, typed.def_scheme[i].ty, &result.interner);
        if json {
            if i.0 > 0 {
                out.push(',');
            }
            let _ = write!(out, "{{\"name\":{},\"type\":{}}}", json_str(name), json_str(&ty));
        } else {
            let _ = writeln!(out, "{name} : {ty}");
        }
    }
    if json {
        out.push_str("]\n");
    }
    out
}

fn render_diagnostic(path: &str, src: &[u8], index: &LineIndex, d: &Diagnostic) -> String {
    let p = index.elm_position(src, d.primary.start);
    let kind = match d.kind {
        DiagKind::Error => "error",
        DiagKind::Limit => "limit",
        DiagKind::Internal => "internal error",
    };
    format!(
        "{path}:{}:{}: {kind} [{} {}]: {}\n",
        p.line,
        p.col,
        d.phase.as_str(),
        d.code.0,
        d.message
    )
}

/// The module's diagnostics, rendered; with `syntax_only`, only the Syntax phase's.
fn diagnostics_text(m: &ModuleOutcome, path: &str, syntax_only: bool) -> String {
    m.diagnostics
        .iter()
        .filter(|d| !syntax_only || d.phase == nuni_base::Phase::Syntax)
        .map(|d| render_diagnostic(path, m.source.bytes(), &m.line_index, d))
        .collect()
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        ["dump", what @ ("tokens" | "cst" | "types"), rest @ ..] => {
            let json = rest.contains(&"--json");
            let file = match rest.iter().filter(|a| **a != "--json").collect::<Vec<_>>()[..] {
                [file] if rest.len() <= 2 => *file,
                _ => return Err(USAGE.into()),
            };
            let result = single_module(Path::new(file))?;
            let m = result.modules.first().ok_or("no module")?;
            let tree = m.tree.as_ref().ok_or("no syntax tree")?;
            let out = match *what {
                "tokens" => dump_tokens(m, tree, json),
                "cst" => dump_cst(tree, json),
                _ => dump_types(&result, m, json),
            };
            print!("{out}");
            eprint!("{}", diagnostics_text(m, file, *what != "types"));
            Ok(ExitCode::SUCCESS)
        }
        ["check", dir] => {
            let (project, paths) =
                nuni_elm_project::load_with_paths(Path::new(dir)).map_err(|e| e.to_string())?;
            // The loader returns one relative path per module of the root package, in order.
            let path_of: std::collections::HashMap<&str, &str> = project.packages[project.root]
                .modules
                .iter()
                .zip(&paths)
                .map(|(m, p)| (m.name.as_str(), p.as_str()))
                .collect();
            let result = check(&project, &Options::default());
            let mut failed = false;
            for m in &result.modules {
                let label = match path_of.get(m.name.as_str()) {
                    Some(p) => Path::new(dir).join(p).display().to_string(),
                    None => format!("{dir}:{}", m.name),
                };
                eprint!("{}", diagnostics_text(m, &label, false));
                let v = match m.verdict {
                    Verdict::Accept => "ok".to_owned(),
                    Verdict::Reject(p) => format!("rejected ({})", p.as_str()),
                    Verdict::Blocked => "blocked".to_owned(),
                    Verdict::ProjectError => "import cycle".to_owned(),
                    Verdict::Limit => "limit".to_owned(),
                    Verdict::Internal => "internal error".to_owned(),
                };
                failed |= m.verdict != Verdict::Accept;
                println!("{}: {v}", m.name);
            }
            Ok(if failed { ExitCode::from(1) } else { ExitCode::SUCCESS })
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

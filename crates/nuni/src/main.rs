//! The nuni command-line tool.
//!
//! ```text
//! nuni dump tokens <file> [--json]   every token: kind, byte range, text
//! nuni dump cst <file> [--json]      the syntax tree: kind and token range, indented
//! nuni dump types <file> [--expressions] [--json]
//!                                    `name : type` for every top-level definition, or the
//!                                    type of every expression
//! nuni check <dir> [--through PHASE] [--jobs N]
//!                                    check the Elm project in <dir> (its elm.json)
//! nuni --version                     the version, and whether this is a release build
//! ```
//!
//! `dump` treats the file as the single module of an application, named after its header
//! (or `Main`). Exit codes: 0 success, 1 the checked code has errors, 2 usage or IO errors.

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use nuni_base::{DiagKind, Diagnostic, LineIndex, Phase};
use nuni_driver::{ModuleOutcome, Options, ProjectResult, Retain, Verdict, check};
use nuni_syntax::{SyntaxTree, TokenKind};

/// The CLI's two output streams. A reader that goes away (`nuni check DIR | head`, a broken
/// pipe) closes its stream: later writes to it are dropped, and the command runs on to its
/// real exit code instead of panicking as `println!` does. Any other write error (a full
/// disk) is a failure: `main` reports it and exits 2, so truncated output never passes.
#[derive(Default)]
struct Output {
    stdout_closed: bool,
    stderr_closed: bool,
    /// The first write that failed for a reason other than a broken pipe.
    failed: Option<String>,
}

impl Output {
    fn write(&mut self, to_stderr: bool, text: std::fmt::Arguments<'_>) {
        use std::io::Write;
        let closed = if to_stderr { &mut self.stderr_closed } else { &mut self.stdout_closed };
        if *closed {
            return;
        }
        let done = if to_stderr {
            std::io::stderr().lock().write_fmt(text)
        } else {
            std::io::stdout().lock().write_fmt(text)
        };
        if let Err(e) = done {
            *closed = true;
            if e.kind() != std::io::ErrorKind::BrokenPipe && self.failed.is_none() {
                let stream = if to_stderr { "stderr" } else { "stdout" };
                self.failed = Some(format!("nuni: writing to {stream} failed: {e}"));
            }
        }
    }
}

macro_rules! out { ($o:expr, $($t:tt)*) => { $o.write(false, format_args!($($t)*)) } }
macro_rules! outln { ($o:expr, $($t:tt)*) => { $o.write(false, format_args!("{}\n", format_args!($($t)*))) } }
macro_rules! err { ($o:expr, $($t:tt)*) => { $o.write(true, format_args!($($t)*)) } }
macro_rules! errln { ($o:expr, $($t:tt)*) => { $o.write(true, format_args!("{}\n", format_args!($($t)*))) } }

const USAGE: &str = "usage:
  nuni dump tokens <file> [--json]
  nuni dump cst <file> [--json]
  nuni dump types <file> [--expressions] [--json]
  nuni check <dir> [--through PHASE] [--jobs N]
  nuni --version
  nuni --help";

const HELP: &str =
    "nuni: an Elm-syntax compiler frontend (the full syntax, modules, imports, names, types,
patterns and `main`).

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

  nuni dump types <file> [--expressions] [--json]
      The inferred type of every top-level definition, in source order, written as
      Elm writes types, but with aliases expanded: variables a, b, ... in order of
      appearance, constrained ones number, comparable, appendable, compappend (then
      number1, ...), annotation variables under their written names. `?` stands for
      the type of a part that has an error; a type larger than 100,000 nodes ends in
      `…`.
      text:  `name : type`, one per line
      json:  [{\"name\": STRING, \"type\": STRING}, ...]
      With --expressions, the type of every expression instead, ordered by start, then
      end (outer first): `LINE:COL-LINE:COL type`, the end exclusive, as Elm's regions;
      variables named per line.
      json:  [{\"start\": {\"line\": N, \"col\": N}, \"end\": {...}, \"type\": STRING}, ...]

  nuni check <dir> [--through PHASE] [--jobs N]
      Checks the Elm application or package whose elm.json is in <dir>, with its
      dependencies' sources from $ELM_HOME/0.19.1/packages (ELM_HOME defaults to
      ~/.elm; `elm make` installs them there). Prints `Module: ok` or
      `Module: rejected (PHASE)`, `limit`, `blocked`, `import cycle`, ... per module
      of the project (`not compiled` for a module a direct dependency's module of the
      same name shadows: Elm never reads it, and importing the name is ambiguous), and
      every diagnostic on stderr as
      `FILE:LINE:COLUMN: KIND [PHASE CODE]: MESSAGE`. A module with a syntax error
      still reports the errors of its other declarations (one with a syntax error is
      skipped) when every module it imports is accepted, and a module only such modules import is not listed. A dependency
      module nuni does not accept is listed as `dependency PACKAGE Module: VERDICT` (a
      nuni bug: Elm built it), its diagnostics labelled `PACKAGE:Module:LINE:COLUMN`.
      An elm.json Elm would refuse (bad JSON, a missing source directory, an
      application without elm/core or elm/json, missing packages) is an input error.
      `--through` and `--jobs` may come before or after <dir>. --jobs N checks on at
      most N threads (N at least 1; the default is the number of physical cores available;
      a phase with little work uses fewer). NUNI_TIMINGS=1 prints each phase's wall and busy
      time in microseconds on stderr (perf/README.md).
      PHASE is the last phase checked: syntax, imports, names, types, patterns
      (exhaustiveness: missing and redundant patterns) or main (the default: `main` is
      an `Html msg` or a `Program flags model msg` whose flags JSON can carry).

  nuni --version
      `nuni VERSION (release)`, or `(debug)` for a build with debug assertions.

`dump` treats the file as a standalone module, named after its header or `Main` if it
has none (as Elm allows for a file outside the source directories; `check` requires a
header). `dump types` checks it as the one module of an application depending on the
newest elm/core under $ELM_HOME/0.19.1/packages, so the default imports resolve.
`--json` may come before or after <file>. Diagnostics go to stderr: `dump tokens` and
`dump cst` only parse, so they report syntax diagnostics; `dump types` and `check` report
all of them.

LIMITS
  A syntax tree deeper than 512 nodes, a type nested more than 10,000 levels, or type
  inference doing more work than a budget proportional to the module's size gives a
  `limit` diagnostic instead of a verdict (elm 0.19.1 has no such limits). The budget is
  reached by inputs whose types grow exponentially or quadratically with their size,
  such as `x_k = ( x_(k-1), x_(k-1) )` from a polymorphic `x_0`. After a limit, types
  inference did not reach are shown as `?`, and later errors in the module are not
  reported.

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

/// `$ELM_HOME/0.19.1/packages` (`ELM_HOME` defaults to `~/.elm`), where Elm installs
/// package sources.
fn packages_root() -> Result<std::path::PathBuf, String> {
    let home = match std::env::var_os("ELM_HOME") {
        Some(h) => std::path::PathBuf::from(h),
        None => std::path::PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?)
            .join(".elm"),
    };
    Ok(home.join("0.19.1/packages"))
}

fn dump_tokens(src: &[u8], tree: &SyntaxTree, json: bool) -> String {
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

/// `dump types --expressions`: every expression's type, ordered by start, then end
/// descending (outer first), then `ExprId`.
fn dump_expression_types(result: &ProjectResult, m: &ModuleOutcome, json: bool) -> String {
    let Some(typed) = &m.typed else { return if json { "[]\n".into() } else { String::new() } };
    let hir = &typed.hir;
    let mut order: Vec<nuni_ir::ExprId> = hir.exprs.iter_enumerated().map(|(e, _)| e).collect();
    order.sort_by_key(|&e| {
        let (s, t) = hir.expr_span[e];
        (s, std::cmp::Reverse(t), e)
    });
    let src = m.source.bytes();
    let mut out = String::new();
    if json {
        out.push('[');
    }
    for (i, &e) in order.iter().enumerate() {
        let (s, t) = hir.expr_span[e];
        let (a, b) = (m.line_index.elm_position(src, s), m.line_index.elm_position(src, t));
        let ty = nuni_ir::display_type(&typed.types, typed.expr_type[e], &result.interner);
        if json {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"start\":{{\"line\":{},\"col\":{}}},\"end\":{{\"line\":{},\"col\":{}}},\"type\":{}}}",
                a.line,
                a.col,
                b.line,
                b.col,
                json_str(&ty)
            );
        } else {
            let _ = writeln!(out, "{}:{}-{}:{} {ty}", a.line, a.col, b.line, b.col);
        }
    }
    if json {
        out.push_str("]\n");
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

/// Diagnostics, rendered.
fn diagnostics_text(diags: &[Diagnostic], src: &[u8], index: &LineIndex, path: &str) -> String {
    diags.iter().map(|d| render_diagnostic(path, src, index, d)).collect()
}

/// A verdict as `check` prints it.
fn verdict_text(v: Verdict) -> String {
    match v {
        Verdict::Accept => "ok".to_owned(),
        Verdict::Reject(p) => format!("rejected ({})", p.as_str()),
        Verdict::Blocked => "blocked".to_owned(),
        Verdict::ProjectError => "import cycle".to_owned(),
        Verdict::Limit => "limit".to_owned(),
        Verdict::Internal => "internal error".to_owned(),
    }
}

fn run(args: &[String], o: &mut Output) -> Result<ExitCode, String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["--version"] => {
            // A release build has no debug assertions: `nuni_parity bench` refuses the other.
            let build = if cfg!(debug_assertions) { "debug" } else { "release" };
            outln!(o, "nuni {} ({build})", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        ["--help" | "-h" | "help"] => {
            outln!(o, "{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        ["dump", what @ ("tokens" | "cst" | "types"), rest @ ..] => {
            let (file, json, expressions) = dump_args(what, rest)?;
            let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
            if *what == "types" {
                let project = nuni_elm_project::load_file(bytes, &packages_root()?)
                    .map_err(|e| e.to_string())?;
                let options = Options { retain: Retain::TypedIr, ..Options::default() };
                let result = check(&project, &options);
                let m = result.modules.iter().find(|m| m.package == 0).ok_or("no module")?;
                if expressions {
                    out!(o, "{}", dump_expression_types(&result, m, json));
                } else {
                    out!(o, "{}", dump_types(&result, m, json));
                }
                err!(
                    o,
                    "{}",
                    diagnostics_text(&m.diagnostics, m.source.bytes(), &m.line_index, file)
                );
            } else {
                let p = nuni_driver::parse_file(bytes);
                let out = match *what {
                    "tokens" => dump_tokens(p.source.bytes(), &p.tree, json),
                    _ => dump_cst(&p.tree, json),
                };
                out!(o, "{out}");
                err!(
                    o,
                    "{}",
                    diagnostics_text(&p.diagnostics, p.source.bytes(), &p.line_index, file)
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        ["check", rest @ ..] => {
            let (dir, through, jobs) = check_args(rest)?;
            let dir = dir.as_str();
            let load_start = std::time::Instant::now();
            let packages = packages_root()?;
            let threads = jobs.unwrap_or_else(default_threads);
            let (project, paths) = nuni_elm_project::load_with_threads(
                Path::new(dir),
                &nuni_elm_project::Packages { root: &packages, solution: None },
                threads,
            )
            .map_err(|e| e.to_string())?;
            // The loader returns one relative path per module of the root package, in order.
            let path_of: std::collections::HashMap<&str, &str> = project.packages[project.root]
                .modules
                .iter()
                .zip(&paths)
                .map(|(m, p)| (m.name.as_str(), p.as_str()))
                .collect();
            let load = load_start.elapsed();
            let result = check(&project, &Options { through, threads, ..Options::default() });
            let output_start = std::time::Instant::now();
            let mut failed = false;
            // A module read only through syntax-broken modules is one Elm never reads.
            for m in result.modules.iter().filter(|m| !m.hidden) {
                let root = m.package == project.root;
                let label = match path_of.get(m.name.as_str()) {
                    Some(p) if root => Path::new(dir).join(p).display().to_string(),
                    _ => format!("{}:{}", project.packages[m.package].name, m.name),
                };
                // Elm never reads a root module a dependency's shadows: no verdict of its own.
                let shadowing = m.shadowed_by.map(|d| project.packages[d].name.as_str());
                failed |= m.verdict != Verdict::Accept && shadowing.is_none();
                // Elm built every dependency: one that nuni rejects is a nuni bug, reported
                // with its diagnostics; accepted dependency modules are not listed.
                let type_errors = m.diagnostics.iter().any(|d| d.phase == Phase::Types);
                if root || m.verdict != Verdict::Accept || type_errors {
                    err!(
                        o,
                        "{}",
                        diagnostics_text(&m.diagnostics, m.source.bytes(), &m.line_index, &label)
                    );
                }
                if let Some(dep) = shadowing {
                    outln!(o, "{}: not compiled ({dep} exposes a module of this name)", m.name);
                } else if root {
                    outln!(o, "{}: {}", m.name, verdict_text(m.verdict));
                } else if m.verdict != Verdict::Accept {
                    outln!(
                        o,
                        "dependency {} {}: {}",
                        project.packages[m.package].name,
                        m.name,
                        verdict_text(m.verdict)
                    );
                } else if type_errors {
                    // Elm built it, so its type errors do not reject it; they are still nuni's
                    // to explain (a nuni bug, or an Elm accident in the ledger).
                    outln!(
                        o,
                        "dependency {} {}: accepted (elm built it), with type errors nuni finds",
                        project.packages[m.package].name,
                        m.name
                    );
                }
            }
            if std::env::var_os("NUNI_TIMINGS").is_some_and(|v| v == "1") {
                print_timings(o, load, &result.timings, output_start.elapsed());
            }
            // The process ends next: freeing every module's tree, source and interface one by
            // one would only delay that (plan M6, CP5: 1.4 ms on noredink-ui), so they are left
            // to the exit.
            std::mem::forget(result);
            std::mem::forget(project);
            Ok(if failed { ExitCode::from(1) } else { ExitCode::SUCCESS })
        }
        [] => Err(USAGE.into()),
        ["dump", ..] => Err(format!("dump: expected tokens, cst or types, then a file\n{USAGE}")),
        [cmd, ..] => Err(format!("unknown command {cmd:?}\n{USAGE}")),
    }
}

/// `dump`'s arguments: one file, `--json`, and for `types` `--expressions`, in any order.
fn dump_args<'s>(what: &str, args: &[&'s str]) -> Result<(&'s str, bool, bool), String> {
    let (mut file, mut json, mut expressions) = (None, false, false);
    for &a in args {
        let flag = match a {
            "--json" => &mut json,
            "--expressions" if what == "types" => &mut expressions,
            _ if a.starts_with("--") => {
                return Err(format!("dump {what}: unknown option {a:?}\n{USAGE}"));
            }
            _ if file.is_some() => {
                return Err(format!("dump {what}: one file only (also got {a:?})\n{USAGE}"));
            }
            _ => {
                file = Some(a);
                continue;
            }
        };
        if *flag {
            return Err(format!("dump {what}: {a} given twice\n{USAGE}"));
        }
        *flag = true;
    }
    let file = file.ok_or_else(|| format!("dump {what}: which file?\n{USAGE}"))?;
    Ok((file, json, expressions))
}

/// `check`'s arguments: one directory and an optional `--through PHASE` (or
/// `--through=PHASE`), in any order.
fn check_args(args: &[&str]) -> Result<(String, Phase, Option<usize>), String> {
    let (mut dir, mut through, mut jobs) = (None, None, None);
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        // `--NAME VALUE` or `--NAME=VALUE`.
        let mut value = |name: &str, what: &str| -> Result<Option<&str>, String> {
            if a == format!("--{name}") {
                let v =
                    it.next().ok_or_else(|| format!("check: --{name} needs {what}\n{USAGE}"))?;
                return Ok(Some(v));
            }
            Ok(a.strip_prefix(&format!("--{name}=")))
        };
        if let Some(p) = value("through", "a phase")? {
            if through.is_some() {
                return Err(format!("check: --through given twice\n{USAGE}"));
            }
            through = Some(Phase::parse(p).ok_or_else(|| {
                let all = Phase::ALL.map(Phase::as_str).join(", ");
                format!("unknown phase {p:?}; the phases are {all}\n{USAGE}")
            })?);
        } else if let Some(n) = value("jobs", "a number of threads")? {
            if jobs.is_some() {
                return Err(format!("check: --jobs given twice\n{USAGE}"));
            }
            jobs = Some(n.parse::<usize>().ok().filter(|&n| n >= 1).ok_or_else(|| {
                format!("check: --jobs needs a number of threads, at least 1 (got {n:?})\n{USAGE}")
            })?);
        } else if a.starts_with('-') {
            return Err(format!("check: unknown option {a:?}\n{USAGE}"));
        } else if dir.is_some() {
            return Err(format!("check: one directory only (also got {a:?})\n{USAGE}"));
        } else {
            dir = Some(a.to_owned());
        }
    }
    let dir = dir.ok_or_else(|| format!("check: which directory?\n{USAGE}"))?;
    Ok((dir, through.unwrap_or(Phase::Main), jobs))
}

/// `check`'s default thread count: the physical cores this process may use. SMT siblings
/// slow the jobs more than they add (plan M6, CP5: noredink-ui 30.9 ms on 12 threads, 33.4
/// on 24). Linux's topology names each core's CPUs; elsewhere, or if it cannot be read, every
/// CPU available.
fn default_threads() -> usize {
    let available = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut cores = std::collections::BTreeSet::new();
    if let Ok(dir) = std::fs::read_dir("/sys/devices/system/cpu") {
        for e in dir.flatten() {
            let name = e.file_name();
            let is_cpu = name
                .to_str()
                .and_then(|n| n.strip_prefix("cpu"))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            if is_cpu
                && let Ok(siblings) =
                    std::fs::read_to_string(e.path().join("topology/core_cpus_list"))
            {
                cores.insert(siblings.trim().to_owned());
            }
        }
    }
    if cores.is_empty() { available } else { cores.len().min(available) }
}

/// When `main` started, for `NUNI_TIMINGS`'s total.
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// `NUNI_TIMINGS=1` (perf/README.md): one stderr line per phase, the CLI's own load and
/// output first and last, then the total since `main` started.
fn print_timings(
    o: &mut Output,
    load: std::time::Duration,
    phases: &[nuni_driver::PhaseTime],
    output: std::time::Duration,
) {
    let mut line =
        |name: &str, wall: std::time::Duration, busy: std::time::Duration, threads: u32| {
            errln!(
                o,
                "timing {name} wall={} busy={} threads={threads}",
                wall.as_micros(),
                busy.as_micros()
            );
        };
    line("load", load, load, 1);
    for p in phases {
        line(p.name, p.wall, p.busy, p.threads);
    }
    line("output", output, output, 1);
    let total = STARTED.get().map(|t| t.elapsed()).unwrap_or_default();
    line("total", total, total, 1);
}

fn main() -> ExitCode {
    STARTED.get_or_init(std::time::Instant::now);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut o = Output::default();
    let code = match run(&args, &mut o) {
        Ok(code) => code,
        Err(e) => {
            errln!(&mut o, "{e}");
            ExitCode::from(2)
        }
    };
    match o.failed.take() {
        Some(why) => {
            errln!(&mut o, "{why}");
            ExitCode::from(2)
        }
        None => code,
    }
}

//! The elmx command-line tool.
//!
//! ```text
//! elmx dump tokens <file> [--json]   every token: kind, byte range, text
//! elmx dump cst <file> [--json]      the syntax tree: kind and token range, indented
//! elmx dump types <file> [--expressions] [--json]
//!                                    `name : type` for every top-level definition, or the
//!                                    type of every expression
//! elmx check <dir> [--through PHASE] [--jobs N]
//!                                    check the Elm project in <dir> (its elm.json)
//! elmx build <file> [-o OUT]         compile the program `main` is: a `Task String ()` or a `String`
//! elmx run <file> [ARGUMENT...]      compile it, run it, and pass its exit through
//! elmx --version                     the version, and whether this is a release build
//! ```
//!
//! `dump` treats the file as the single module of an application, named after its header
//! (or `Main`), as `build` and `run` do. Exit codes: 0 success, 1 the checked code has errors,
//! 2 usage, IO or C compiler errors; `run` exits as its program does.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use elmx::toolchain::{self, CompileError, Profile};
use elmx_base::{DiagKind, Diagnostic, LineIndex, Phase};
use elmx_driver::{
    BuildOptions, Line, ModuleOutcome, Options, ProjectResult, Retain, Roots, Verdict, check,
};
use elmx_syntax::dump::json_str;

/// The CLI's two output streams. A reader that goes away (`elmx check DIR | head`, a broken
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
                self.failed = Some(format!("elmx: writing to {stream} failed: {e}"));
            }
        }
    }
}

macro_rules! out { ($o:expr, $($t:tt)*) => { $o.write(false, format_args!($($t)*)) } }
macro_rules! outln { ($o:expr, $($t:tt)*) => { $o.write(false, format_args!("{}\n", format_args!($($t)*))) } }
macro_rules! err { ($o:expr, $($t:tt)*) => { $o.write(true, format_args!($($t)*)) } }
macro_rules! errln { ($o:expr, $($t:tt)*) => { $o.write(true, format_args!("{}\n", format_args!($($t)*))) } }

const USAGE: &str = "usage:
  elmx dump tokens <file> [--json]
  elmx dump cst <file> [--json]
  elmx dump types <file> [--expressions] [--json]
  elmx check <dir> [--through PHASE] [--jobs N]
  elmx build <file> [-o OUT]
  elmx run <file> [ARGUMENT...]
  elmx --version
  elmx --help";

const HELP: &str =
    "elmx: a compiler from Elm to native programs, with reference counting.

COMMANDS
  elmx dump tokens <file> [--json]
      Every token of the file, trivia included, in order. Their byte ranges tile the
      file, so the bytes they cover reproduce it exactly; the text column shows
      invalid UTF-8 as U+FFFD.
      text:  one line per token: KIND, then the byte range START..END, then the text
             as a quoted, escaped string. Example: `LowerName      0..1 \"x\"`
      json:  [{\"kind\": KIND, \"start\": N, \"end\": N, \"text\": STRING}, ...]

  elmx dump cst <file> [--json]
      The lossless syntax tree. Each node covers a half-open range of token indices
      FIRST..END (see `dump tokens`) and owns the trivia before its first token.
      text:  one line per node, indented two spaces per level: KIND FIRST..END
      json:  {\"kind\": KIND, \"first_token\": N, \"end_token\": N, \"children\": [...]}

  elmx dump types <file> [--expressions] [--json]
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

  elmx check <dir> [--through PHASE] [--jobs N]
      Checks the Elm application or package whose elm.json is in <dir>. elm/core is elmx's
      own; other dependencies' sources come from $ELM_HOME/0.19.1/packages (ELM_HOME
      defaults to ~/.elm; `elm make` installs them there). Prints `Module: ok` or
      `Module: rejected (PHASE)`, `limit`, `blocked`, `import cycle`, ... per module
      of the project (`not compiled` for a module a direct dependency's module of the
      same name shadows: Elm never reads it, and importing the name is ambiguous), and
      every diagnostic on stderr as
      `FILE:LINE:COLUMN: KIND [PHASE CODE]: MESSAGE`, KIND one of `error`, `limit`,
      `internal error` or `note`. The import graph rejects a module in an import cycle
      (`import cycle`) or one importing a module with problems (`blocked`) with no error
      of its own; a note says why (2005: N counts the modules that import one another in
      the cycle's tangle; 2006: one per imported module with problems) and counts as no
      error. A module with a syntax error
      still reports the errors of its other declarations (one with a syntax error is
      skipped) when every module it imports is accepted; a dependency module read only
      through such modules is not listed. A dependency
      module elmx does not accept is listed as `dependency PACKAGE Module: VERDICT` (a
      elmx bug: Elm built it), its diagnostics labelled `PACKAGE:Module:LINE:COLUMN`.
      An elm.json Elm would refuse (bad JSON, a missing source directory, an
      application without elm/core, missing packages) is an input error.
      `--through` and `--jobs` may come before or after <dir>. --jobs N checks on at
      most N threads (N at least 1; the default is the number of physical cores available;
      a phase with little work uses fewer). ELMX_TIMINGS=1 prints each phase's wall and busy
      time in microseconds on stderr (perf/README.md).
      PHASE is the last phase checked: syntax, imports, names, types, patterns
      (exhaustiveness: missing and redundant patterns) or main (the default: `main` is
      a `Task String ()` or a `String`; or what Elm has it be, which elmx does not build).

  elmx build <file> [-o OUT]
      Compiles the file to a native program that runs its `main`, a `Task String ()` (if it
      fails, its `String` goes to stderr and the exit status is 1), or prints it, a `String`,
      and a newline. A file in a source directory of the nearest elm.json is
      built with that project's modules and dependencies; any other file is a program by
      itself, with elm/core. A primitive `main` reaches that elmx lacks is a `backend`
      error (8001 or 8002). The C program goes to .elmx/MODULE.c and the binary to OUT (default
      .elmx/MODULE), in the current directory; the C compiler is $ELMX_CC (default
      `cc`; one program, without flags). Diagnostics go to stderr as `check` prints them. ELMX_TIMINGS=1 prints
      `check`'s timing lines, with the backend's stages (core, mono, optimize, low, trmc, perceus, c) and the C
      compiler (cc) after the phases (perf/README.md).

  elmx run <file> [ARGUMENT...]
      Builds the file as `build` does, to .elmx/MODULE, then runs it with the arguments: its output, and
      its exit status as elmx's. A program that stops writes `elmx: trap KIND` on stderr
      (for todo, followed by its message as written) and exits with its status: todo (12,
      `Debug.todo`), incomplete-match (13), function-equality (14: `==` on functions), stack (20:
      recursion too deep) and out-of-memory (21). A program killed by a signal exits
      128 plus the signal's number. `Int` is 64 bits and wraps; dividing by zero gives 0.
      ELMX_MEMORY (a size such as 512M) limits the program's memory; the default is the
      machine's or its cgroup's.
      ELMX_CORES is how many cores its servers use; the default is all it may.

  elmx --version
      `elmx VERSION (release)`, or `(debug)` for a build with debug assertions.

`dump` treats the file as a standalone module, named after its header or `Main` if it
has none (as Elm allows for a file outside the source directories; `check` requires a
header). `dump types` checks it as the one module of an application depending on the
elm/core built into elmx, so the default imports resolve.
`--json` may come before or after <file>. Diagnostics go to stderr: `dump tokens` and
`dump cst` only parse, so they report syntax diagnostics; `dump types` and `check` report
all of them.

LIMITS
  A syntax tree deeper than 512 nodes, a type nested more than 10,000 levels, or type
  inference doing more work than a budget proportional to the module's size gives a
  `limit` diagnostic instead of a verdict (elm 0.19.1 has no such limits). The budget is
  reached by inputs whose types grow exponentially or quadratically with their size,
  such as `x_k = ( x_(k-1), x_(k-1) )` from a polymorphic `x_0`. After a type limit,
  types inference did not reach are shown as `?`, and its later type errors are not
  reported; a syntax limit skips only its declaration.

EXIT CODES
  0  success (for check: every module accepted, or `not compiled`; dump exits 0 even when the file has
     errors, which it reports on stderr)
  1  check found a rejected module; build or run found an error in the program
  2  usage or input errors, or the C compiler could not run or failed
  run exits with its program's status: 0, a trap's (12-21), or 128 plus a signal's number";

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

/// `dump types --expressions`: every expression's type, ordered by start, then end
/// descending (outer first), then `ExprId`.
fn dump_expression_types(result: &ProjectResult, m: &ModuleOutcome, json: bool) -> String {
    let Some(typed) = &m.typed else { return if json { "[]\n".into() } else { String::new() } };
    let hir = &typed.hir;
    let mut order: Vec<elmx_ir::ExprId> = hir.exprs.iter_enumerated().map(|(e, _)| e).collect();
    order.sort_by_key(|&e| {
        let at = hir.expr_span[e];
        (at.start, std::cmp::Reverse(at.end), e)
    });
    let src = m.source.bytes();
    let mut out = String::new();
    if json {
        out.push('[');
    }
    for (i, &e) in order.iter().enumerate() {
        let at = hir.expr_span[e];
        let (a, b) =
            (m.line_index.elm_position(src, at.start), m.line_index.elm_position(src, at.end));
        let ty = elmx_ir::display_type(&typed.types, typed.expr_type[e], &result.interner);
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
        let ty = elmx_ir::display_type(&typed.types, typed.def_scheme[i].ty, &result.interner);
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
        DiagKind::Note => "note",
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
            // A release build has no debug assertions: `elmx_parity bench` refuses the other.
            let build = if cfg!(debug_assertions) { "debug" } else { "release" };
            outln!(o, "elmx {} ({build})", env!("CARGO_PKG_VERSION"));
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
                let project = elmx_elm_project::load_file(bytes);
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
                let p = elmx_driver::parse_file(bytes);
                let out = match *what {
                    "tokens" => elmx_syntax::dump::tokens(p.source.bytes(), &p.tree, json),
                    _ => elmx_syntax::dump::cst(&p.tree, json),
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
        [command @ ("build" | "run"), rest @ ..] => build_command(command, rest, o),
        ["check", rest @ ..] => {
            let (dir, through, jobs) = check_args(rest)?;
            let dir = dir.as_str();
            let load_start = std::time::Instant::now();
            let packages = packages_root()?;
            let threads = jobs.unwrap_or_else(default_threads);
            let (project, paths) = elmx_elm_project::load_with_threads(
                Path::new(dir),
                &elmx_elm_project::Packages { root: &packages, solution: None },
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
            let listing = elmx_driver::listing(&project, &result);
            for l in &listing.modules {
                let m = &result.modules[l.module];
                let root = m.package == project.root;
                let label = match path_of.get(m.name.as_str()) {
                    Some(p) if root => Path::new(dir).join(p).display().to_string(),
                    _ => format!("{}:{}", project.packages[m.package].name, m.name),
                };
                if l.diagnostics {
                    err!(
                        o,
                        "{}",
                        diagnostics_text(&m.diagnostics, m.source.bytes(), &m.line_index, &label)
                    );
                }
                let package = &project.packages[m.package].name;
                match l.line {
                    Some(Line::Shadowed(dep)) => outln!(
                        o,
                        "{}: not compiled ({} exposes a module of this name)",
                        m.name,
                        project.packages[dep].name
                    ),
                    Some(Line::Root(v)) => outln!(o, "{}: {}", m.name, verdict_text(v)),
                    Some(Line::Dependency(v)) => {
                        outln!(o, "dependency {package} {}: {}", m.name, verdict_text(v));
                    }
                    Some(Line::DependencyTypeErrors) => outln!(
                        o,
                        "dependency {package} {}: accepted (elm built it), with type errors elmx finds",
                        m.name
                    ),
                    None => {}
                }
            }
            if std::env::var_os("ELMX_TIMINGS").is_some_and(|v| v == "1") {
                print_timings(o, load, &result.timings, &[], output_start.elapsed());
            }
            // The process ends next: freeing every module's tree, source and interface one by
            // one would only delay that (plan M6, CP5: 1.4 ms on noredink-ui), so they are left
            // to the exit.
            std::mem::forget(result);
            std::mem::forget(project);
            Ok(ExitCode::from(listing.exit))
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

/// `build`'s and `run`'s arguments: one file, and for `build` `-o OUT`, in any order.
fn build_args<'s>(command: &str, args: &[&'s str]) -> Result<(&'s str, Option<&'s str>), String> {
    let (mut file, mut out) = (None, None);
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        if a == "-o" && command == "build" {
            let o = it.next().ok_or_else(|| format!("build: -o needs a path\n{USAGE}"))?;
            if out.replace(*o).is_some() {
                return Err(format!("build: -o given twice\n{USAGE}"));
            }
        } else if a.starts_with('-') {
            return Err(format!("{command}: unknown option {a:?}\n{USAGE}"));
        } else if file.replace(a).is_some() {
            return Err(format!("{command}: one file only (also got {a:?})\n{USAGE}"));
        }
    }
    let file = file.ok_or_else(|| format!("{command}: which file?\n{USAGE}"))?;
    Ok((file, out))
}

/// `elmx build` and `elmx run`: builds the program of FILE into OUT (`.elmx/<Module>` by
/// default); `run` then runs it and exits with its exit code.
fn build_command(command: &str, args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    // What follows the file to run is the program's.
    let (args, given) = match args {
        [file, given @ ..] if command == "run" => (&[*file][..], given),
        _ => (args, &[][..]),
    };
    let (file, out) = build_args(command, args)?;
    if let Some(out) = out {
        check_output(file, Path::new(out))?;
    }
    let load_start = std::time::Instant::now();
    let owner = elmx_elm_project::project_of(Path::new(file)).map_err(|e| e.to_string())?;
    let (project, paths, entry) = match owner {
        Some((dir, entry)) => {
            let packages = elmx_elm_project::Packages { root: &packages_root()?, solution: None };
            let (project, paths) =
                elmx_elm_project::load_with(&dir, &packages).map_err(|e| e.to_string())?;
            let paths = paths.iter().map(|p| dir.join(p).display().to_string()).collect();
            (project, paths, Some(entry))
        }
        None => {
            let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
            (elmx_elm_project::load_file(bytes), vec![file.to_owned()], None)
        }
    };
    let load = load_start.elapsed();
    let options = BuildOptions {
        threads: default_threads(),
        entry: entry.clone(),
        roots: Roots::Main,
        interner_seed: None,
    };
    let build = elmx_driver::build(&project, &options);
    let output_start = std::time::Instant::now();
    // The loader gives a path per module of the root package, in order; a file on its own is
    // named by its header, not by its module's place in the project.
    let path_of: std::collections::HashMap<&str, &str> = project.packages[project.root]
        .modules
        .iter()
        .zip(&paths)
        .map(|(m, p)| (m.name.as_str(), p.as_str()))
        .collect();
    let label = |m: &ModuleOutcome| match m.package == project.root {
        true => path_of.get(m.name.as_str()).copied().unwrap_or(file).to_owned(),
        false => format!("{}:{}", project.packages[m.package].name, m.name),
    };
    let backend = build.stages.iter().flat_map(|s| &s.diagnostics);
    let root = build.result.modules.iter().filter(|m| m.package == project.root);
    for d in root.flat_map(|m| &m.diagnostics).chain(backend) {
        let m = build.result.modules.iter().find(|m| m.file == d.primary.file);
        let m = m.expect("a diagnostic is in a module's file");
        err!(o, "{}", render_diagnostic(&label(m), m.source.bytes(), &m.line_index, d));
    }
    let output = output_start.elapsed();
    let timings = |o: &mut Output, cc: &[(&'static str, std::time::Duration)]| {
        if std::env::var_os("ELMX_TIMINGS").is_some_and(|v| v == "1") {
            let stages = build.stages.iter().flat_map(|s| &s.timings);
            let stages: Vec<_> = stages.chain(cc).copied().collect();
            print_timings(o, load, &build.result.timings, &stages, output);
        }
    };
    let Some(c) = build.c() else {
        timings(o, &[]);
        return Ok(ExitCode::from(1));
    };
    let entry = entry.unwrap_or_else(|| {
        let module = build.result.modules.iter().find(|m| m.package == project.root);
        module.expect("a built program has its module").name.clone()
    });
    let entry = &entry;
    let out = out.map_or_else(|| Path::new(STAGING).join(entry), PathBuf::from);
    let compiling = std::time::Instant::now();
    let staged = stage(c, entry, &out)?;
    timings(o, &[("cc", compiling.elapsed())]);
    let program = (command == "run").then(|| {
        let program = std::process::Command::new(&staged).args(given).spawn();
        program.map_err(|e| format!("elmx: cannot run {}: {e}", staged.display()))
    });
    // Before the program ends, as a server may never do.
    let renamed = std::fs::rename(&staged, &out).map_err(|e| {
        let _ = std::fs::remove_file(&staged);
        format!("elmx: {}: {e}", out.display())
    });
    let code = match program {
        None => ExitCode::SUCCESS,
        Some(program) => {
            use std::os::unix::process::ExitStatusExt;
            let status = program?.wait().map_err(|e| format!("elmx: {e}"))?;
            ExitCode::from(status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0)) as u8)
        }
    };
    renamed.map(|()| code)
}

/// Refuses an OUT that is the program's own source (any path to it) or lies in a directory
/// that does not exist, before anything is built.
fn check_output(file: &str, out: &Path) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    if let (Ok(o), Ok(f)) = (std::fs::metadata(out), std::fs::metadata(file))
        && (o.dev(), o.ino()) == (f.dev(), f.ino())
    {
        return Err(format!("elmx: {} is the program's source", out.display()));
    }
    let dir = directory(out);
    if !dir.is_dir() {
        return Err(format!("elmx: {}: no such directory", dir.display()));
    }
    Ok(())
}

/// The directory `out` is written in.
fn directory(out: &Path) -> &Path {
    out.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

/// Where `build` and `run` keep the C source, and the binary unless `-o` names another place.
const STAGING: &str = ".elmx";

/// Compiles C program `c` of module `entry` into a binary staged beside `out` under a name
/// of this process's own, which it returns; its C source goes to `.elmx/<entry>.c`. Each file
/// is written under a temporary name and renamed into place, so concurrent builds never see
/// one half written.
fn stage(c: &str, entry: &str, out: &Path) -> Result<PathBuf, String> {
    let pid = std::process::id();
    let elmx = Path::new(STAGING);
    std::fs::create_dir_all(elmx).map_err(|e| format!("elmx: {STAGING}: {e}"))?;
    let dir = directory(out);
    let name = out.file_name().ok_or_else(|| format!("elmx: {} is no file", out.display()))?;
    let staged = dir.join(format!(".{}.{pid}", name.to_string_lossy()));
    let source = elmx.join(format!("{entry}.{pid}.c"));
    let compiled = toolchain::compile(c, &source, &staged, Profile::Normal);
    let kept = std::fs::rename(&source, elmx.join(format!("{entry}.c")));
    if kept.is_err() || compiled.is_err() {
        let _ = std::fs::remove_file(&source);
        let _ = std::fs::remove_file(&staged);
    }
    match compiled {
        Ok(()) => kept.map(|()| staged).map_err(|e| format!("elmx: {STAGING}/{entry}.c: {e}")),
        Err(CompileError::Io(e)) => {
            Err(format!("elmx: the C compiler {:?} did not run: {e}", toolchain::cc()))
        }
        Err(CompileError::Compiler(stderr)) => {
            Err(format!("elmx: the C compiler {:?} failed:\n{stderr}", toolchain::cc()))
        }
    }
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

/// When `main` started, for `ELMX_TIMINGS`'s total.
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// `ELMX_TIMINGS=1` (perf/README.md): one stderr line per phase, the CLI's own load and
/// output first and last, then the total since `main` started; `stages` (the backend's and
/// the C compiler's) follow the phases, each run on one thread.
fn print_timings(
    o: &mut Output,
    load: std::time::Duration,
    phases: &[elmx_driver::PhaseTime],
    stages: &[(&str, std::time::Duration)],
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
    for &(name, wall) in stages {
        line(name, wall, wall, 1);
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

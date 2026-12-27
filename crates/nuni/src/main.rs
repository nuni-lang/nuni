//! The nuni command-line tool.
//!
//! `usage.txt` lists the commands and `help.txt` says all of them.
//!
//! `dump` treats the file as the single module of an application, named after its header
//! (or `Main`), as `build` and `run` do. Exit codes: 0 success, 1 the checked code has errors,
//! 2 usage, IO or C compiler errors; `run` exits as its program does.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use nuni::report::{self, Format, Source};
use nuni::toolchain::{self, CompileError, Profile};
use nuni_base::{DiagKind, Diagnostic, LineIndex, Phase, codes};
use nuni_driver::{
    BuildOptions, Line, ModuleOutcome, Options, Origin, Project, ProjectResult, Retain, Roots,
    Verdict, check,
};
use nuni_project::git::Store;
use nuni_project::manifest;
use nuni_syntax::dump::json_str;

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

mod doc;
mod dotenv;
mod explain;
mod fix;
mod format;
mod licenses;
mod lsp;
mod new;
mod packages;
mod test;
mod watch;

const USAGE: &str = include_str!("usage.txt").trim_ascii_end();

const HELP: &str = include_str!("help.txt").trim_ascii_end();

/// Where packages from repositories are kept.
fn store() -> Result<Store, String> {
    let cache = toolchain::cache_dir().ok_or("neither HOME nor XDG_CACHE_HOME is set")?;
    Ok(Store { root: cache.join("packages"), online: true, tell: true })
}

/// The files of a project's modules, as they are named from here.
struct Paths {
    /// Those of the root package's modules, in order.
    root: Vec<String>,
    /// Those of the packages that have files, by package and module.
    others: HashMap<(usize, String), String>,
}

impl Paths {
    /// One file, on its own.
    fn one(path: &str) -> Paths {
        Paths { root: vec![path.to_owned()], others: HashMap::new() }
    }

    /// What messages call `m`.
    fn of(&self, project: &Project, m: &ModuleOutcome) -> String {
        if m.package == project.root {
            // A file on its own is named by its header, not by its place in the project.
            let modules = &project.packages[project.root].modules;
            let at = modules.iter().position(|source| source.name == m.name);
            return self.root.get(at.unwrap_or(0)).cloned().unwrap_or_else(|| m.name.clone());
        }
        let file = self.others.get(&(m.package, m.name.clone())).cloned();
        file.unwrap_or_else(|| format!("{}:{}", project.packages[m.package].name, m.name))
    }
}

/// The project in `dir`, with its tests or without, and the files of its modules.
fn load_project(dir: &Path, threads: usize, tests: bool) -> Result<(Project, Paths), String> {
    let nuni_project::Loaded { project, files } =
        nuni_project::load(dir, &store()?, threads, tests).map_err(|e| e.to_string())?;
    let here = |p: &PathBuf| near(p.strip_prefix(".").unwrap_or(p)).display().to_string();
    let mut others = HashMap::new();
    for (i, (package, files)) in project.packages.iter().zip(&files).enumerate().skip(1) {
        others
            .extend(package.modules.iter().zip(files).map(|(m, f)| ((i, m.name.clone()), here(f))));
    }
    let root = files[project.root].iter().map(here).collect();
    Ok((project, Paths { root, others }))
}

/// `dump types --expressions`: every expression's type, ordered by start, then end
/// descending (outer first), then `ExprId`.
fn dump_expression_types(result: &ProjectResult, m: &ModuleOutcome, json: bool) -> String {
    let Some(typed) = &m.typed else { return if json { "[]\n".into() } else { String::new() } };
    let hir = &typed.hir;
    let mut order: Vec<nuni_ir::ExprId> = hir.exprs.iter_enumerated().map(|(e, _)| e).collect();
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
            (m.line_index.position(src, at.start), m.line_index.position(src, at.end));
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
        let scheme = typed.def_scheme[i];
        let context =
            result.context_names(typed.context(scheme), |k| typed.quantifiers(scheme)[k]);
        let limit = nuni_ir::DISPLAY_NODE_LIMIT;
        let ty = nuni_ir::display_scheme(
            &typed.types,
            scheme.ty,
            &context,
            &result.interner,
            limit,
            usize::MAX,
        );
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

/// A module's problems, each on a line.
fn diagnostics_text(diags: &[Diagnostic], text: &[u8], index: &LineIndex, path: &str) -> String {
    let source = Source { path, text, index };
    diags.iter().map(|d| report::render(d, source, Format::Short, false)).collect()
}

/// Writes one of module `m`'s problems where `format` has it.
fn print_problem(o: &mut Output, d: &Diagnostic, m: &ModuleOutcome, path: &str, format: Format) {
    let source = Source { path, text: m.source.bytes(), index: &m.line_index };
    let text = report::render(d, source, format, format == Format::Human && report::colors());
    match format {
        Format::Json => out!(o, "{text}"),
        Format::Human | Format::Short => err!(o, "{text}"),
    }
}

/// `1 module`, `2 modules`.
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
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
    let mut a: Vec<&str> = args.iter().map(String::as_str).collect();
    let watched = ["check", "run", "build", "test", "bench"];
    let own = a.iter().position(|&a| a == "--" || a.ends_with(".nuni")).unwrap_or(a.len());
    if a.first().is_some_and(|c| watched.contains(c))
        && let Some(at) = a[..own].iter().position(|&a| a == "--watch")
    {
        a.remove(at);
        return watch::command(&a, o);
    }
    match a.as_slice() {
        ["--version"] => {
            // A release build has no debug assertions.
            let build = if cfg!(debug_assertions) { "debug" } else { "release" };
            outln!(o, "nuni {} ({build})", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        ["licenses"] => {
            out!(o, "{}", licenses::text());
            Ok(ExitCode::SUCCESS)
        }
        ["--help" | "-h" | "help"] => {
            outln!(o, "{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        ["dump", what @ ("tokens" | "cst" | "types"), rest @ ..] => {
            let (file, json, expressions) = dump_args(what, rest)?;
            if *what == "types" && Path::new(file).is_dir() {
                if json {
                    return Err(format!("dump types: --json takes a file, not a project\n{USAGE}"));
                }
                let (project, _) = load_project(Path::new(file), default_threads(), true)?;
                let options = Options { retain: Retain::TypedIr, ..Options::default() };
                let result = check(&project, &options);
                for m in &result.modules {
                    out!(o, "module {}\n", m.name);
                    let text = if expressions {
                        dump_expression_types(&result, m, false)
                    } else {
                        dump_types(&result, m, false)
                    };
                    out!(o, "{text}\n");
                    err!(
                        o,
                        "{}",
                        diagnostics_text(&m.diagnostics, m.source.bytes(), &m.line_index, &m.name)
                    );
                }
                return Ok(ExitCode::SUCCESS);
            }
            let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
            if *what == "types" {
                let project = nuni_project::load_file(bytes);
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
                    "tokens" => nuni_syntax::dump::tokens(p.source.bytes(), &p.tree, json),
                    _ => nuni_syntax::dump::cst(&p.tree, json),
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
        ["format", rest @ ..] => format::command(rest, o),
        ["test", rest @ ..] => test::command(rest, o),
        ["bench", rest @ ..] => test::bench(rest, o),
        ["explain", rest @ ..] => explain::command(rest, o),
        ["lsp", rest @ ..] => lsp::command(rest),
        ["doc", rest @ ..] => doc::command(rest, o),
        ["add", rest @ ..] => packages::add(rest, o),
        ["remove", rest @ ..] => packages::remove(rest, o),
        ["update", rest @ ..] => packages::update(rest, o),
        ["tree", rest @ ..] => packages::tree(rest, o),
        ["new", rest @ ..] => new::command(rest, o),
        [command @ ("build" | "run"), rest @ ..] => build_command(command, rest, o),
        ["check", rest @ ..] => {
            let (format, rest) = message_format("check", rest)?;
            let (place, through, jobs, fixes) = check_args(&rest)?;
            let load_start = std::time::Instant::now();
            let threads = jobs.unwrap_or_else(default_threads);
            let dir = project_at(Path::new(&place)).map_err(|e| e.to_string())?;
            let (mut project, mut paths) = match &dir {
                Some(dir) => load_project(dir, threads, false)?,
                None => {
                    let bytes = std::fs::read(&place).map_err(|e| format!("{place}: {e}"))?;
                    (nuni_project::load_file(bytes), Paths::one(&place))
                }
            };
            let options = Options { through, threads, ..Options::default() };
            let mut load = load_start.elapsed();
            let mut result = check(&project, &options);
            let mut fixed = fix::Fixed::default();
            if fixes {
                (result, fixed) = fix::apply(&mut project, &paths.root, result, &options)?;
            }
            // The tests after what they are of, which must not need them.
            if let Some(dir) =
                dir.filter(|d| d.join("tests").is_dir() || d.join("benchmarks").is_dir())
                && nuni_driver::listing(&project, &result).exit == 0
            {
                let load_start = std::time::Instant::now();
                (project, paths) = load_project(&dir, threads, true)?;
                load += load_start.elapsed();
                result = check(&project, &options);
                if fixes {
                    let more;
                    (result, more) = fix::apply(&mut project, &paths.root, result, &options)?;
                    fixed.errors += more.errors;
                    fixed.imports += more.imports;
                }
            }
            if fixed.errors > 0 && format == Format::Human {
                outln!(o, "Fixed {}.", count(fixed.errors, "error"));
            }
            if fixed.imports > 0 && format == Format::Human {
                outln!(o, "Removed what was not used of {}.", count(fixed.imports, "import"));
            }
            let output_start = std::time::Instant::now();
            let listing = nuni_driver::listing(&project, &result);
            let (mut problems, mut unchecked) = (0, 0);
            for l in &listing.modules {
                let m = &result.modules[l.module];
                let label = paths.of(&project, m);
                if l.diagnostics {
                    for d in &m.diagnostics {
                        problems += usize::from(d.kind != DiagKind::Note);
                        if format != Format::Human || d.code != codes::BLOCKED_BY {
                            print_problem(o, d, m, &label, format);
                        }
                    }
                }
                if format != Format::Short {
                    unchecked += usize::from(l.line == Some(Line::Root(Verdict::Blocked)));
                    continue;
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
                        "dependency {package} {}: accepted, with type errors: a bug of nuni",
                        m.name
                    ),
                    None => {}
                }
            }
            // What is of no use is said once all is right, and changes no exit code.
            let mut unused = 0;
            if problems == 0 && listing.exit == 0 {
                for m in result.modules.iter().filter(|m| m.package == project.root) {
                    unused += m.warnings.len();
                    let label = paths.of(&project, m);
                    m.warnings.iter().for_each(|d| print_problem(o, d, m, &label, format));
                }
            }
            if format == Format::Human {
                let modules = count(project.packages[project.root].modules.len(), "module");
                if problems == 0 && listing.exit == 0 {
                    outln!(o, "No errors in {modules}.");
                    if unused > 0 {
                        outln!(o, "`nuni check --fix` removes what is not used.");
                    }
                } else if unchecked == 0 {
                    errln!(o, "{} in {modules}.", count(problems, "error"));
                } else {
                    let not = count(unchecked, "module");
                    errln!(o, "{}; {not} not checked for them.", count(problems, "error"));
                }
            }
            if std::env::var_os("NUNI_TIMINGS").is_some_and(|v| v == "1") {
                print_timings(o, load, &result.timings, &[], output_start.elapsed());
            }
            // The process ends next: freeing every module's tree, source and interface one by
            // one would only delay that (1.4 ms on noredink-ui), so they are left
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

/// Takes `--message-format FORMAT` out of `args`; for `run`, only before the file.
fn message_format<'s>(command: &str, args: &[&'s str]) -> Result<(Format, Vec<&'s str>), String> {
    let (mut format, mut rest) = (None, Vec::new());
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        let value = match a.strip_prefix("--message-format") {
            Some("") => it.next().copied().unwrap_or(""),
            Some(v) if v.starts_with('=') => &v[1..],
            _ => {
                rest.push(a);
                if command == "run" {
                    rest.extend(it);
                    break;
                }
                continue;
            }
        };
        let given = Format::parse(value).ok_or_else(|| {
            format!("{command}: --message-format is human, short or json (got {value:?})\n{USAGE}")
        })?;
        if format.replace(given).is_some() {
            return Err(format!("{command}: --message-format given twice\n{USAGE}"));
        }
    }
    Ok((format.unwrap_or(Format::Human), rest))
}

/// The directory of the project `place`, a directory or a file, is in: the nearest nuni.toml's,
/// upward. `None` for a file outside any project.
fn project_at(place: &Path) -> std::io::Result<Option<PathBuf>> {
    let error =
        |e: std::io::Error| std::io::Error::new(e.kind(), format!("{}: {e}", place.display()));
    let is_file = std::fs::metadata(place).map_err(error)?.is_file();
    let start = if is_file { directory(place) } else { place };
    if start.join(manifest::FILE).exists() {
        return Ok(Some(start.to_owned()));
    }
    let full = start.canonicalize().map_err(error)?;
    match full.ancestors().skip(1).find(|d| d.join(manifest::FILE).exists()) {
        Some(dir) => Ok(Some(near(dir))),
        None if is_file => Ok(None),
        // Loading it says what is missing.
        None => Ok(Some(start.to_owned())),
    }
}

/// `dir` as named from here if it is below, as files in messages are.
fn near(dir: &Path) -> PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    match dir.strip_prefix(&here) {
        Ok(below) if below.as_os_str().is_empty() => ".".into(),
        Ok(below) => below.to_owned(),
        Err(_) => dir.to_owned(),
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

/// `build`'s and `run`'s arguments: a file, `--release`, and for `build` `-o OUT`, in any
/// order.
fn build_args<'s>(
    command: &str,
    args: &[&'s str],
) -> Result<(Option<&'s str>, Option<&'s str>, bool), String> {
    let (mut file, mut out, mut release) = (None, None, false);
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        if a == "--release" && !release {
            release = true;
        } else if a == "-o" && command == "build" {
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
    Ok((file, out, release))
}

/// `nuni build` and `nuni run`: builds the program of FILE, or of the module `Main` in the project
/// around here, into OUT (`.nuni/<Module>` in the project by default); `run` then runs it and exits
/// with its exit code.
fn build_command(command: &str, args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    let (format, args) = message_format(command, args)?;
    let args = args.as_slice();
    // What follows the file to run is the program's.
    let (args, given) = match args.iter().position(|&a| a == "--" || !a.starts_with('-')) {
        Some(at) if command == "run" && args[at] == "--" => (&args[..at], &args[at + 1..]),
        Some(file) if command == "run" => args.split_at(file + 1),
        _ => (args, &[][..]),
    };
    let (file, out, release) = build_args(command, args)?;
    let load_start = std::time::Instant::now();
    let directory = match file {
        Some(file) => Some(Path::new(file)).filter(|f| f.is_dir()),
        None => Some(Path::new(".")),
    };
    let owner = match (directory, file) {
        (None, Some(file)) => nuni_project::project_of(Path::new(file))
            .map_err(|e| e.to_string())?
            .map(|(dir, entry)| (near(&dir), entry)),
        (at, _) => {
            let dir = project_at(at.unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
            let dir = dir.filter(|d| d.join(manifest::FILE).exists());
            let place = file.map_or("here".into(), |f| format!("in {f}"));
            Some((
                dir.ok_or_else(|| format!("{command}: no project {place}: which file?\n{USAGE}"))?,
                "Main".into(),
            ))
        }
    };
    let kept = owner.as_ref().map_or_else(|| STAGING.into(), |(dir, _)| dir.join(STAGING));
    let root = owner.as_ref().map(|(dir, _)| dir.clone());
    let (project, paths, entry) = match owner {
        Some((dir, entry)) => {
            let (project, paths) = load_project(&dir, default_threads(), false)?;
            if !project.packages[project.root].modules.iter().any(|m| m.name == entry) {
                return Err(format!(
                    "{command}: the project in {} has no module {entry}",
                    dir.display()
                ));
            }
            (project, paths, Some(entry))
        }
        None => {
            let file = file.expect("a file in no project");
            let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
            (nuni_project::load_file(bytes), Paths::one(file), None)
        }
    };
    if let Some(out) = out {
        check_output(&paths.root, Path::new(out))?;
    }
    let load = load_start.elapsed();
    let options = BuildOptions {
        threads: default_threads(),
        entry: entry.clone(),
        roots: Roots::Main,
        interner_seed: None,
    };
    let build = nuni_driver::build(&project, &options);
    let output_start = std::time::Instant::now();
    let backend = build.stages.as_ref().map_or(&[][..], |s| &s.diagnostics);
    problems(o, &project, &paths, &build.result, backend, format);
    let output = output_start.elapsed();
    let timings = |o: &mut Output, cc: &[(&'static str, std::time::Duration)]| {
        if std::env::var_os("NUNI_TIMINGS").is_some_and(|v| v == "1") {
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
    let out = out.map_or_else(|| kept.join(entry), PathBuf::from);
    let compiling = std::time::Instant::now();
    let parts = build.stages.as_ref().and_then(|s| s.parts.as_ref()).filter(|_| !release);
    let staged = stage(c, parts, entry, &out, &kept)?;
    timings(o, &[("cc", compiling.elapsed())]);
    std::fs::rename(&staged, &out).map_err(|e| {
        let _ = std::fs::remove_file(&staged);
        format!("nuni: {}: {e}", out.display())
    })?;
    if command == "build" {
        if format == Format::Human {
            outln!(o, "Built {}.", out.display());
        }
        return Ok(ExitCode::SUCCESS);
    }
    // From here on this process is the program: signals reach it, and its exit is its own.
    use std::os::unix::process::CommandExt as _;
    let program = if out.is_absolute() { out } else { Path::new(".").join(out) };
    let mut run = std::process::Command::new(&program);
    if let Some(dir) = &root {
        dotenv::give(&mut run, dir)?;
    }
    let error = run.args(given).exec();
    Err(format!("nuni: cannot run {}: {error}", program.display()))
}

/// Shows what is wrong with `project`, whose root package's modules are in `paths`: what the
/// frontend found, in `result`, and what the backend did. Returns how many errors.
fn problems(
    o: &mut Output,
    project: &Project,
    paths: &Paths,
    result: &ProjectResult,
    backend: &[Diagnostic],
    format: Format,
) -> usize {
    let own = |m: &&_| {
        let m: &ModuleOutcome = m;
        m.package == project.root || project.packages[m.package].origin != Origin::Library
    };
    // The library's are shown only if nothing else says why there is no program.
    let silent = backend.is_empty() && result.modules.iter().filter(own).flat_map(|m| &m.diagnostics).all(|d| d.code == codes::BLOCKED_BY);
    let shown = result.modules.iter().filter(|m| silent || own(m));
    let mut problems = 0;
    for d in shown.flat_map(|m| &m.diagnostics).chain(backend) {
        let m = result.modules.iter().find(|m| m.file == d.primary.file);
        let m = m.expect("a diagnostic is in a module's file");
        problems += usize::from(d.kind != DiagKind::Note);
        if format != Format::Human || d.code != codes::BLOCKED_BY {
            print_problem(o, d, m, &paths.of(project, m), format);
        }
    }
    if format == Format::Human && problems > 0 {
        errln!(o, "{}.", count(problems, "error"));
    }
    problems
}

/// Refuses an OUT that is one of the program's own sources (any path to it) or another file that
/// is no program, or that lies in a directory that does not exist, before anything is built.
fn check_output(sources: &[String], out: &Path) -> Result<(), String> {
    use std::io::Read as _;
    use std::os::unix::fs::MetadataExt;
    if let Ok(o) = std::fs::metadata(out) {
        let same = |f: std::fs::Metadata| (o.dev(), o.ino()) == (f.dev(), f.ino());
        if sources.iter().any(|f| std::fs::metadata(f).is_ok_and(same)) {
            return Err(format!("nuni: {} is the program's source", out.display()));
        }
        let mut start = [0; 4];
        let read = std::fs::File::open(out).and_then(|mut f| f.read(&mut start));
        if o.is_file() && read.is_ok_and(|n| n > 0) && &start != b"\x7fELF" {
            return Err(format!("nuni: {} is there and is no program", out.display()));
        }
    }
    let dir = directory(out);
    if !dir.is_dir() {
        return Err(format!("nuni: {}: no such directory", dir.display()));
    }
    Ok(())
}

/// The directory `out` is written in.
fn directory(out: &Path) -> &Path {
    out.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

/// Where `build` and `run` keep the C source, and the binary unless `-o` names another place.
const STAGING: &str = ".nuni";

/// Compiles C program `c` of module `entry`, or the same in `parts`, into a binary staged beside
/// `out` under a name of this process's own, which it returns; its C source goes to `<entry>.c` in
/// directory `nuni`, with the parts' objects. Each file
/// is written under a temporary name and renamed into place, so concurrent builds never see
/// one half written.
fn stage(
    c: &str,
    parts: Option<&nuni_c::Parts>,
    entry: &str,
    out: &Path,
    nuni: &Path,
) -> Result<PathBuf, String> {
    let pid = std::process::id();
    let named = nuni.display();
    std::fs::create_dir_all(nuni).map_err(|e| format!("nuni: {named}: {e}"))?;
    let dir = directory(out);
    let name = out.file_name().ok_or_else(|| format!("nuni: {} is no file", out.display()))?;
    let staged = dir.join(format!(".{}.{pid}", name.to_string_lossy()));
    let source = nuni.join(format!("{entry}.{pid}.c"));
    let compiled = match parts {
        None => toolchain::compile(c, &source, &staged, Profile::Normal),
        Some(parts) => std::fs::write(&source, c).map_err(CompileError::Io).and_then(|()| {
            let objects = nuni.join("objects");
            let jobs = default_threads();
            toolchain::compile_parts(parts, &objects, &staged, Profile::Development, jobs)
        }),
    };
    let kept = std::fs::rename(&source, nuni.join(format!("{entry}.c")));
    if kept.is_err() || compiled.is_err() {
        let _ = std::fs::remove_file(&source);
        let _ = std::fs::remove_file(&staged);
    }
    match compiled {
        Ok(()) => kept.map(|()| staged).map_err(|e| format!("nuni: {named}/{entry}.c: {e}")),
        Err(CompileError::Io(e)) => {
            Err(format!("nuni: the C compiler {:?} did not run: {e}", toolchain::cc()))
        }
        Err(CompileError::Compiler(stderr)) => {
            Err(format!("nuni: the C compiler {:?} failed:\n{stderr}", toolchain::cc()))
        }
        Err(CompileError::NoOpenSsl) => Err(
            "nuni: this program uses `Tls`, which needs OpenSSL with its headers. Install your system's package for \
             it: `openssl` on Arch, `libssl-dev` on Debian and Ubuntu, `openssl-devel` on Fedora."
                .to_owned(),
        ),
    }
}

/// `check`'s arguments, in any order: a directory or a file, `--through PHASE`, `--jobs N` and
/// `--fix`.
fn check_args(args: &[&str]) -> Result<(String, Phase, Option<usize>, bool), String> {
    let (mut dir, mut through, mut jobs, mut fix) = (None, None, None, false);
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
        } else if a == "--fix" && !fix {
            fix = true;
        } else if a.starts_with('-') {
            return Err(format!("check: unknown option {a:?}\n{USAGE}"));
        } else if dir.is_some() {
            return Err(format!("check: one directory or file only (also got {a:?})\n{USAGE}"));
        } else {
            dir = Some(a.to_owned());
        }
    }
    Ok((dir.unwrap_or_else(|| ".".to_owned()), through.unwrap_or(Phase::Main), jobs, fix))
}

/// `check`'s default thread count: the physical cores this process may use. SMT siblings
/// slow the jobs more than they add (noredink-ui 30.9 ms on 12 threads, 33.4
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
/// output first and last, then the total since `main` started; `stages` (the backend's and
/// the C compiler's) follow the phases, each run on one thread.
fn print_timings(
    o: &mut Output,
    load: std::time::Duration,
    phases: &[nuni_driver::PhaseTime],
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

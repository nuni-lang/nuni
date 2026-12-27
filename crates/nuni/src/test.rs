//! `nuni test`: a program that runs every test the modules in `tests/` expose, and what it says.
//! `nuni bench`: one that measures every benchmark in `benchmarks/`.
//!
//! The program runs the tests one after the other and writes a line before and after each
//! (`library/test/src/Test/Runner.nuni`). If one ends the program or takes too long, it has failed,
//! and another process goes on with the next.

use std::io::{BufRead, BufReader, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use nuni::report::{self, Format};
use nuni_base::Symbol;
use nuni_core::Trap;
use nuni_driver::{
    BuildOptions, ModuleSource, Options, ProjectResult, Retain, Roots, build, check,
};
use nuni_project::json;
use nuni_ir::TypeView;
use nuni_syntax::dump::json_str;

use super::{
    Output, STAGING, USAGE, count, default_threads, load_project, message_format, problems,
    dotenv, project_at, stage,
};

/// The module of the program made here.
const RUNNER: &str = "NuniTests";

/// What a program is made of here.
struct Kind {
    command: &'static str,
    /// Where its modules are.
    dir: &'static str,
    /// What one is called, and where its type is.
    what: &'static str,
    home: &'static str,
    /// The module of the library that runs them.
    runner: &'static str,
}

const TESTS: Kind =
    Kind { command: "test", dir: "tests", what: "test", home: "Test.Case", runner: "Test.Runner" };

const BENCHMARKS: Kind = Kind {
    command: "bench",
    dir: "benchmarks",
    what: "benchmark",
    home: "Benchmark.Case",
    runner: "Benchmark.Runner",
};

/// How long a test may take.
const LIMIT: Duration = Duration::from_secs(60);

pub(super) fn command(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    made(&TESTS, args, o, run)
}

pub(super) fn bench(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    made(&BENCHMARKS, args, o, measure)
}

/// Builds the program of `kind` and has `run` run it, given what names are to contain.
fn made(
    kind: &Kind,
    args: &[&str],
    o: &mut Output,
    run: fn(&Program, &str, Format, &mut Output) -> Result<ExitCode, String>,
) -> Result<ExitCode, String> {
    let command = kind.command;
    let (format, rest) = message_format(command, args)?;
    let (files, filter, release) = arguments(command, &rest)?;
    let near = files.first().map_or(Path::new("."), |f| Path::new(f));
    let dir = project_at(near).map_err(|e| e.to_string())?;
    let dir = dir.ok_or_else(|| format!("{command}: {} is in no project", near.display()))?;
    let place = dir.join(kind.dir);
    if !place.is_dir() {
        return Err(format!("{command}: there is no directory {}", place.display()));
    }
    let threads = default_threads();
    let (mut project, paths) = load_project(&dir, threads, true)?;
    let wanted = chosen(command, &place, &files, &paths.root)?;

    let options = Options { threads, retain: Retain::TypedIr, ..Options::default() };
    let checked = check(&project, &options);
    if problems(o, &project, &paths, &checked, &[], format) > 0 {
        return Ok(ExitCode::FAILURE);
    }
    let modules: Vec<&str> = (project.packages[project.root].modules.iter().zip(&wanted))
        .filter_map(|(m, &wanted)| wanted.then_some(m.name.as_str()))
        .collect();
    let (found, hidden) = values(kind, &checked, &modules);
    for name in &hidden {
        errln!(
            o,
            "{command}: {name} is a {} its module does not expose, so it would never run",
            kind.what
        );
    }
    if !hidden.is_empty() {
        return Ok(ExitCode::FAILURE);
    }
    if found.is_empty() {
        errln!(o, "{command}: no module in {} exposes a {}", place.display(), kind.what);
        return Ok(ExitCode::FAILURE);
    }
    let root = &mut project.packages[project.root];
    root.modules.push(runner(kind, &found));
    root.test_modules.push(RUNNER.into());
    let options = BuildOptions {
        threads,
        entry: Some(RUNNER.into()),
        roots: Roots::Main,
        interner_seed: None,
    };
    let built = build(&project, &options);
    let backend = built.stages.as_ref().map_or(&[][..], |s| &s.diagnostics);
    if problems(o, &project, &paths, &built.result, backend, format) > 0 {
        return Ok(ExitCode::FAILURE);
    }
    let refused = || format!("{command}: nuni did not build its own runner");
    let stages = built.stages.as_ref().ok_or_else(refused)?;
    let c = stages.c.as_ref().ok_or_else(refused)?;
    // How long something takes is asked of the program that will be used.
    let parts = stages.parts.as_ref().filter(|_| !release && command != "bench");
    let kept = dir.join(STAGING);
    // It can take a while, in which nothing else is said.
    let waits = format == Format::Human && std::io::stderr().is_terminal();
    if waits {
        eprint!("Building the {}s…", kind.what);
    }
    let path = stage(c, parts, RUNNER, &kept.join(RUNNER), &kept);
    if waits {
        eprint!("\r\x1b[K");
    }
    let program = Program { path: path?, dir };
    run(&program, filter, format, o)
}

/// The files, what tests' names are to contain, and whether to build them optimized.
fn arguments<'s>(command: &str, args: &[&'s str]) -> Result<(Vec<&'s str>, &'s str, bool), String> {
    let (mut files, mut filter, mut release) = (Vec::new(), None, false);
    let mut args = args.iter();
    while let Some(&a) = args.next() {
        let value = match a.strip_prefix("--filter") {
            Some("") => Some(
                *args.next().ok_or_else(|| format!("{command}: --filter needs a text\n{USAGE}"))?,
            ),
            Some(v) => v.strip_prefix('='),
            None => None,
        };
        if let Some(value) = value {
            if filter.replace(value).is_some() {
                return Err(format!("{command}: --filter given twice\n{USAGE}"));
            }
        } else if a == "--release" && !release && command == "test" {
            release = true;
        } else if a.starts_with('-') {
            return Err(format!("{command}: unknown option {a:?}\n{USAGE}"));
        } else {
            files.push(a);
        }
    }
    Ok((files, filter.unwrap_or(""), release))
}

/// Which of the modules in `paths` are to run: those of `files` (a directory stands for what is
/// in it) that are in `place`, or all there if none are given.
fn chosen(
    command: &str,
    place: &Path,
    files: &[&str],
    paths: &[String],
) -> Result<Vec<bool>, String> {
    let full = |p: &Path| p.canonicalize().map_err(|e| format!("{}: {e}", p.display()));
    let place = full(place)?;
    let given: Vec<PathBuf> = files.iter().map(|f| full(Path::new(f))).collect::<Result<_, _>>()?;
    let mut used = vec![false; given.len()];
    let mut wanted = Vec::new();
    for path in paths {
        let path = full(Path::new(path))?;
        let mut is = given.is_empty();
        for (file, used) in given.iter().zip(&mut used) {
            if path.starts_with(file) {
                (is, *used) = (true, true);
            }
        }
        wanted.push(is && path.starts_with(&place));
    }
    match used.iter().position(|used| !used) {
        Some(i) => Err(format!("{command}: {} is no module of the project", files[i])),
        None => Ok(wanted),
    }
}

/// The exposed values of `modules` that are of `kind`, as `Module.name`, and the others at the top
/// level that nothing in their module mentions.
fn values(kind: &Kind, result: &ProjectResult, modules: &[&str]) -> (Vec<String>, Vec<String>) {
    let names = &result.interner;
    let is = |s: Symbol, text: &str| names.resolve(s) == text;
    let (mut found, mut hidden) = (Vec::new(), Vec::new());
    for m in result.modules.iter().filter(|m| modules.contains(&m.name.as_str())) {
        let interface = &result.interfaces[m.id.0 as usize];
        for value in &interface.values {
            let ty = interface.types.unalias(value.scheme.ty);
            let TypeView::App(con, _) = interface.types.view(ty) else { continue };
            if !(is(con.author, "nuni") && is(con.module, kind.home)) {
                continue;
            }
            let name = names.resolve(value.name);
            if value.exposed {
                found.push(format!("{}.{name}", m.name));
            } else if m.tree.as_ref().is_some_and(|tree| mentions(tree, m.source.bytes(), name) < 2)
            {
                hidden.push(format!("{}.{name}", m.name));
            }
        }
    }
    (found, hidden)
}

/// How many declarations of the module begin with `name` or have it in them.
fn mentions(tree: &nuni_syntax::SyntaxTree, source: &[u8], name: &str) -> usize {
    use nuni_syntax::TokenKind as T;
    let tokens: Vec<(T, &[u8])> = (0..tree.tokens.len() as u32)
        .filter(|&t| !tree.token_kind(t).is_trivia())
        .map(|t| {
            let (start, end) = tree.tokens.range(t);
            (tree.token_kind(t), &source[start as usize..end as usize])
        })
        .collect();
    // Its annotation, `name :`, is no use.
    let annotation = |i: usize| tokens.get(i + 1).is_some_and(|next| next.0 == T::Colon);
    let named = |i: &usize| tokens[*i].1 == name.as_bytes() && !annotation(*i);
    (0..tokens.len()).filter(named).count()
}

/// The module that runs `tests`.
fn runner(kind: &Kind, tests: &[String]) -> ModuleSource {
    let mut modules: Vec<&str> = tests.iter().filter_map(|t| Some(t.rsplit_once('.')?.0)).collect();
    modules.dedup();
    let imports: String = modules.iter().map(|m| format!("import {m}\n")).collect();
    let list: Vec<String> = tests
        .iter()
        .map(|t| format!("( {}, {t} )", json_str(t.rsplit_once('.').map_or("", |t| t.0))))
        .collect();
    let source = format!(
        "module {RUNNER} exposing (main)\n\nimport {0}\n{imports}\n\n\
         main =\n    {0}.run\n        [ {1}\n        ]\n",
        kind.runner,
        list.join("\n        , ")
    );
    ModuleSource { name: RUNNER.into(), bytes: source.into_bytes(), in_source_dir: true }
}

/// A built program, removed when done with.
struct Program {
    path: PathBuf,
    /// The project it is of.
    dir: PathBuf,
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// A test that has begun.
struct Begun {
    number: i64,
    names: Vec<String>,
}

/// What `program` wrote.
enum Wrote {
    Line(Vec<u8>),
    End,
}

/// Runs the tests and says how they went.
fn run(
    program: &Program,
    filter: &str,
    format: Format,
    o: &mut Output,
) -> Result<ExitCode, String> {
    let started = Instant::now();
    let (mut passed, mut failed, mut from) = (0, 0, 0);
    loop {
        let mut child = Command::new(&program.path);
        dotenv::give(&mut child, &program.dir)?;
        let mut child = child
            .args([&from.to_string(), filter])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("test: cannot run the tests: {e}"))?;
        let lines = lines(&mut child);
        let mut begun: Option<Begun> = None;
        let mut deadline = Instant::now() + LIMIT;
        let why = loop {
            match lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Wrote::Line(line)) => {
                    let Some(at) = line.iter().position(|&b| b == 0x1e) else {
                        show(&line);
                        continue;
                    };
                    show(&line[..at]);
                    let record =
                        std::str::from_utf8(&line[at + 1..]).ok().and_then(|t| json::parse(t).ok());
                    let record = record.ok_or("test: the tests wrote a line that only nuni may")?;
                    deadline = Instant::now() + LIMIT;
                    match (begun.take(), record.get("passed")) {
                        (Some(test), Some(ok)) => {
                            let message = record.get("message").and_then(|m| m.as_str());
                            debug_assert_eq!(
                                matches!(ok, json::Value::Bool(true)),
                                message.is_none()
                            );
                            *(if message.is_none() { &mut passed } else { &mut failed }) += 1;
                            tell(&test, message, format, o);
                        }
                        _ => begun = test(&record),
                    }
                }
                Ok(Wrote::End) | Err(RecvTimeoutError::Disconnected) => {
                    let status = child.wait().map_err(|e| format!("test: {e}"))?;
                    break (!status.success() || begun.is_some()).then(|| end(status));
                }
                Err(RecvTimeoutError::Timeout) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Some(format!("It took longer than {} seconds.", LIMIT.as_secs()));
                }
            }
        };
        match (why, begun) {
            (None, _) => break,
            (Some(why), None) => return Err(format!("test: outside any test: {why}")),
            (Some(why), Some(test)) => {
                failed += 1;
                tell(&test, Some(&why), format, o);
                from = test.number + 1;
            }
        }
    }
    let time = started.elapsed().as_millis();
    if format == Format::Json {
        outln!(o, "{{\"passed\":{passed},\"failed\":{failed},\"milliseconds\":{time}}}");
    } else if passed + failed == 0 {
        errln!(o, "test: no test's name has {filter:?} in it");
        return Ok(ExitCode::FAILURE);
    } else if failed == 0 {
        outln!(o, "{} passed in {time} ms.", count(passed, "test"));
    } else {
        outln!(o, "{failed} of {} failed, in {time} ms.", count(passed + failed, "test"));
    }
    Ok(if failed == 0 && passed > 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// What `child` writes, line by line as it comes.
fn lines(child: &mut Child) -> Receiver<Wrote> {
    let mut output = BufReader::new(child.stdout.take().expect("piped"));
    let (send, lines) = channel();
    std::thread::spawn(move || {
        loop {
            let mut line = Vec::new();
            let wrote = match output.read_until(b'\n', &mut line) {
                Ok(1..) => Wrote::Line(line),
                _ => Wrote::End,
            };
            let end = matches!(wrote, Wrote::End);
            if send.send(wrote).is_err() || end {
                return;
            }
        }
    });
    lines
}

/// What the tests wrote themselves: on stderr, as it is no result.
fn show(bytes: &[u8]) {
    let _ = std::io::stderr().lock().write_all(bytes);
}

/// The test `record` begins.
fn test(record: &json::Value) -> Option<Begun> {
    let number = match record.get("number")? {
        json::Value::Number(n) => n.parse().ok()?,
        _ => return None,
    };
    let names = record.get("names")?.as_array()?;
    Some(Begun {
        number,
        names: names.iter().filter_map(|n| Some(n.as_str()?.to_owned())).collect(),
    })
}

/// How a program ended that should have gone on.
fn end(status: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt as _;
    let trap = status.code().and_then(|code| Trap::from_exit(code, Vec::new()));
    match (trap, status.code(), status.signal()) {
        (Some(Trap::Todo(_)), ..) => "It reached a `Debug.todo`, shown above.".into(),
        (Some(Trap::OutOfRange(_)), ..) => "It changed a place outside of a list, shown above.".into(),
        (Some(Trap::Stack), ..) => "It ran out of stack: a recursion is too deep.".into(),
        (Some(Trap::OutOfMemory), ..) => "It ran out of memory.".into(),
        (Some(trap), ..) => {
            let line = String::from_utf8_lossy(&trap.line()).into_owned();
            format!("It stopped the program: {}.", line.trim_start_matches("nuni: trap "))
        }
        (None, Some(code), _) => format!("It ended the program with exit code {code}."),
        (None, None, signal) => format!("Signal {} ended the program.", signal.unwrap_or(0)),
    }
}

/// Says how `test` went: a failure, with why, or for machines any.
fn tell(test: &Begun, failure: Option<&str>, format: Format, o: &mut Output) {
    if format == Format::Json {
        let names: Vec<String> = test.names.iter().map(|n| json_str(n)).collect();
        let message = failure.map(|m| format!(",\"message\":{}", json_str(m))).unwrap_or_default();
        outln!(o, "{{\"test\":[{}],\"passed\":{}{message}}}", names.join(","), failure.is_none());
        return;
    }
    let Some(message) = failure else { return };
    let (red, dim, off) =
        if report::colors() { ("\x1b[31m", "\x1b[2m", "\x1b[0m") } else { ("", "", "") };
    let (name, groups) = test.names.split_last().expect("a test has a name");
    for group in groups {
        outln!(o, "{dim}↓ {group}{off}");
    }
    outln!(o, "{red}✗ {name}{off}\n");
    for line in message.lines() {
        outln!(o, "{}", format!("    {line}").trim_end());
    }
    outln!(o, "");
}

/// Runs the benchmarks and says how long each takes.
fn measure(
    program: &Program,
    filter: &str,
    format: Format,
    o: &mut Output,
) -> Result<ExitCode, String> {
    let mut child = Command::new(&program.path)
        .arg(filter)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("bench: cannot run the benchmarks: {e}"))?;
    let lines = lines(&mut child);
    // The groups the last one was in, and the time of the first in them.
    let mut last: Option<(Vec<String>, f64)> = None;
    while let Ok(Wrote::Line(line)) = lines.recv() {
        let Some(at) = line.iter().position(|&b| b == 0x1e) else {
            show(&line);
            continue;
        };
        show(&line[..at]);
        let text = String::from_utf8_lossy(&line[at + 1..]).into_owned();
        if format == Format::Json {
            out!(o, "{text}");
            last = Some(Default::default());
            continue;
        }
        let (names, samples) =
            measured(&text).ok_or("bench: a benchmark wrote what only nuni may")?;
        let (name, groups) = names.split_last().ok_or("bench: a benchmark without a name")?;
        let quarter = samples.len() / 4;
        let (low, median, high) =
            (samples[quarter], samples[samples.len() / 2], samples[samples.len() - 1 - quarter]);
        let first = match &last {
            Some((same, first)) if same == groups => Some(*first),
            _ => {
                if last.is_some() {
                    outln!(o, "");
                }
                outln!(o, "{}", groups.join(" > "));
                None
            }
        };
        let beside = first.map(|first| format!("  {:.2}x", median / first)).unwrap_or_default();
        let spread = 50.0 * (high - low) / median;
        outln!(o, "  {name:<32}{:>10}  ±{spread:>4.1} %{beside}", duration(median));
        last = Some((groups.to_vec(), first.unwrap_or(median)));
    }
    let status = child.wait().map_err(|e| format!("bench: {e}"))?;
    if !status.success() {
        return Err(format!("bench: {}", end(status)));
    }
    if last.is_none() {
        errln!(o, "bench: no benchmark's name has {filter:?} in it");
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}

/// A benchmark's names and its samples, sorted, in nanoseconds a call.
fn measured(text: &str) -> Option<(Vec<String>, Vec<f64>)> {
    let record = json::parse(text).ok()?;
    let names = record.get("names")?.as_array()?;
    let samples = record.get("samples")?.as_array()?.iter().map(|n| match n {
        json::Value::Number(n) => n.parse().ok(),
        _ => None,
    });
    let samples: Vec<f64> = samples.collect::<Option<_>>()?;
    (!samples.is_empty())
        .then(|| (names.iter().filter_map(|n| Some(n.as_str()?.to_owned())).collect(), samples))
}

/// So many nanoseconds, in three digits or so.
fn duration(ns: f64) -> String {
    let (value, unit) = match ns {
        ..1e3 => (ns, "ns"),
        ..1e6 => (ns / 1e3, "µs"),
        ..1e9 => (ns / 1e6, "ms"),
        _ => (ns / 1e9, "s"),
    };
    let digits = if value < 10.0 { 2 } else { usize::from(value < 100.0) };
    format!("{value:.digits$} {unit}")
}

//! The backend on test programs (invariants B-I1 to B-I6): a program built
//! as `nuni run` builds it, every stage checked (B-I1–B-I3, B-I6), and the differential (B-I4):
//! lowered Core's `eval`, monomorphic Core's, optimized Core's, Low's and the binary's, normal and sanitized,
//! agree.

use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use nuni::toolchain::{self, Profile};
use nuni_base::Diagnostic;
use nuni_core::{Outcome, Trap};
use nuni_driver::{Build, BuildOptions, Project, Roots, Stages};

/// `project` built from `roots`: `main` of its module `Main`, or every monomorphic
/// definition.
pub fn build(project: &Project, roots: Roots) -> Build {
    build_seeded(project, roots, None)
}

/// [`build`], with symbols numbered by an interner of `seed` (the I12 test mode) if given.
pub fn build_seeded(project: &Project, roots: Roots, seed: Option<u64>) -> Build {
    let entry = Some("Main".into());
    let options = BuildOptions { threads: 1, entry, roots, interner_seed: seed };
    nuni_driver::build(project, &options)
}

/// Why a program has no C.
#[derive(Debug)]
pub enum Failure {
    /// The backend reported what its roots reach, or the entry rule failed.
    Reported(Vec<Diagnostic>),
    /// A stage broke its invariant (B-I1, B-I2, B-I3 or B-I6): a nuni bug.
    Broken(String),
}

/// Checks each of `stages` (B-I1–B-I3, B-I6), down to C.
pub fn checked(stages: &Stages) -> Result<(), Failure> {
    let broken = |what: &str, e: &[String]| Failure::Broken(format!("{what}: {e:?}"));
    nuni_core::check(&stages.core).map_err(|e| broken("B-I1", &first(&e)))?;
    for (mono, _) in stages.mono.iter().chain(&stages.optimized) {
        let checked = nuni_core::check(mono).and(nuni_core::check_monomorphic(mono));
        checked.map_err(|e| broken("B-I1, B-I2", &first(&e)))?;
    }
    if let Some(low) = &stages.low {
        nuni_low::check_ownership(low).map_err(|e| broken("B-I3, B-I6", &first(&e)))?;
    }
    match stages.c {
        Some(_) => Ok(()),
        None => Err(Failure::Reported(stages.diagnostics.clone())),
    }
}

/// The first few of `errors`, for a message.
fn first(errors: &[impl std::fmt::Debug]) -> Vec<String> {
    errors.iter().take(3).map(|e| format!("{e:?}")).collect()
}

/// Every way a program is built.
pub const EVERY: [Profile; 3] = [Profile::Normal, Profile::Development, Profile::Sanitize];

/// How long a test binary may run.
const RUN_LIMIT: Duration = Duration::from_secs(60);

/// The memory a test binary may use (`NUNI_MEMORY`): little enough that the suite's
/// out-of-memory traps come quickly and its threads fit its memory cap together.
pub const TEST_MEMORY: &str = "1G";

/// C program `c` compiled under `profile` in `dir`, run with [`TEST_MEMORY`], and how it
/// ended (a signal, an unknown exit or a run past [`RUN_LIMIT`] is an error).
pub fn compiled(c: &str, dir: &Path, profile: Profile) -> Result<Outcome, String> {
    run_binary(binary(c, dir, profile)?)
}

/// How `binary` ends, run as [`compiled`] does.
pub fn run_binary(binary: PathBuf) -> Result<Outcome, String> {
    toolchain::run(Command::new(binary).env("NUNI_MEMORY", TEST_MEMORY), RUN_LIMIT)
}

/// C program `c` compiled under `profile` in `dir`: the binary.
pub fn binary(c: &str, dir: &Path, profile: Profile) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let binary = dir.join(match profile {
        Profile::Normal => "normal",
        Profile::Development => return Err("a development build is of parts".into()),
        Profile::Sanitize => "sanitized",
    });
    let source = binary.with_extension("c");
    toolchain::compile(c, &source, &binary, profile).map_err(|e| format!("{e:?}"))?;
    Ok(binary)
}

/// The program in `parts` as a development build in `dir`: the binary. Programs built in
/// directories beside each other share objects.
pub fn development(parts: &nuni_c::Parts, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let binary = dir.join("development");
    let objects = dir.with_file_name("objects");
    toolchain::compile_parts(parts, &objects, &binary, Profile::Development, 1)
        .map_err(|e| format!("{e:?}"))?;
    Ok(binary)
}

/// What the runs of a program agree on.
#[derive(Debug, PartialEq, Eq)]
pub enum Agreement {
    /// Every run gives this outcome, rendered.
    Agree(Vec<u8>),
    /// A run hit a limit of its own (a resource trap) where another did not: each stage's
    /// outcome, rendered.
    Inconclusive(Vec<(&'static str, Vec<u8>)>),
}

/// The differential on checked `stages` (B-I4): lowered, monomorphic and optimized Core
/// and Low evaluated, the C compiled in `dir` under each of `profiles` and run, judged by [`agreement`].
pub fn differential(
    stages: &Stages,
    dir: &Path,
    profiles: &[Profile],
) -> Result<Agreement, String> {
    let (mono, roots) = stages.mono.as_ref().ok_or("no monomorphic program")?;
    let (optimized, main) = stages.optimized.as_ref().ok_or("no optimized program")?;
    let c = stages.c.as_ref().ok_or("no C program")?;
    let mut runs = vec![
        ("lowered", nuni_core::eval(&stages.core, &stages.roots[..1])),
        ("monomorphic", nuni_core::eval(mono, &roots[..1])),
        ("optimized", nuni_core::eval(optimized, main)),
        ("low", nuni_low::eval(stages.low.as_ref().ok_or("no Low program")?)),
    ];
    for &profile in profiles {
        let (stage, binary) = match profile {
            Profile::Normal => ("binary", binary(c, dir, profile)),
            Profile::Development => {
                let parts = stages.parts.as_ref().ok_or("no program in parts")?;
                ("development binary", development(parts, dir))
            }
            Profile::Sanitize => ("sanitized binary", binary(c, dir, profile)),
        };
        let outcome = binary.and_then(run_binary).map_err(|e| format!("{stage}: {e}"))?;
        runs.push((stage, outcome));
    }
    agreement(&runs)
}

/// What `runs` (each stage's outcome) agree on. An interpreter that cannot run the program
/// is a gap in nuni's interpreters, never a semantic difference; runs that end differently,
/// but for a resource trap, are a nuni bug.
fn agreement(runs: &[(&'static str, Outcome)]) -> Result<Agreement, String> {
    for (stage, outcome) in runs {
        if let Some(Trap::Internal(why)) = &outcome.trap {
            return Err(format!("an interpreter gap: {stage} eval cannot run it: {why}"));
        }
    }
    let first = &runs[0].1;
    if runs.iter().all(|(_, o)| o == first) {
        return Ok(Agreement::Agree(render(first)));
    }
    let rendered = runs.iter().map(|(stage, o)| (*stage, render(o))).collect();
    if runs.iter().any(|(_, o)| o.trap.as_ref().is_some_and(|t| t.is_resource())) {
        Ok(Agreement::Inconclusive(rendered))
    } else {
        let runs: Vec<_> = rendered.iter().map(|(s, o)| (s, String::from_utf8_lossy(o))).collect();
        Err(format!("the runs disagree: {runs:?}"))
    }
}

/// An outcome as a `.out` file has it: the output, then the trap's stderr line and the exit
/// status it gives, if a trap stopped the run.
pub fn render(outcome: &Outcome) -> Vec<u8> {
    let mut out = outcome.output.clone();
    if let Some(trap) = &outcome.trap {
        out.extend(trap.line());
        out.push(b'\n');
        if let Some(code) = trap.exit_code() {
            out.extend(format!("exit {code}\n").into_bytes());
        }
    }
    out
}

/// A program of `tests/run/`: its name, path and source, and what its `.out` records.
pub struct RunProgram {
    /// The file's stem.
    pub name: String,
    /// The `.nuni` file.
    pub path: PathBuf,
    /// Its source.
    pub source: String,
    /// The rendered outcome its `.out` holds.
    pub out: Vec<u8>,
}

/// Every program of directory `dir` (`tests/run/`), by name.
pub fn run_programs(dir: &Path) -> Result<Vec<RunProgram>, String> {
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "nuni"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let name = path.file_stem().expect("a stem").to_string_lossy().into_owned();
            let source =
                String::from_utf8(read(&path)?).map_err(|_| format!("{name}: not UTF-8"))?;
            let out = read(&path.with_extension("out"))?;
            Ok(RunProgram { name, path, source, out })
        })
        .collect()
}

/// Runs every program of `dir` (see [`run_programs`]) as the differential does, each built
/// in its own directory under `builds`, in [`EVERY`] way: how many there are, and a line
/// for each whose runs disagree with its `.out` or with each other. A resource trap leaves
/// the runs inconclusive, which is a failure unless the `.out` expects it.
pub fn programs_agree(dir: &Path, builds: &Path) -> Result<(usize, Vec<String>), String> {
    let programs = run_programs(dir)?;
    let failures = side_by_side(&programs, |RunProgram { name, source, out: want, .. }| {
        let build = build(&crate::load::file(source.clone().into_bytes()), Roots::Main);
        let Some(stages) = &build.stages else {
            return Some(format!("{name}: rejected"));
        };
        if let Err(e) = checked(stages) {
            return Some(format!("{name}: {e:?}"));
        }
        match differential(stages, &builds.join(name), &EVERY) {
            Ok(Agreement::Agree(got)) if got == *want => None,
            Ok(Agreement::Agree(got)) => Some(format!(
                "{name}:\n  got  {:?}\n  want {:?}",
                String::from_utf8_lossy(&got),
                String::from_utf8_lossy(want)
            )),
            Ok(Agreement::Inconclusive(runs)) => {
                let runs = runs
                    .iter()
                    .map(|(run, out)| format!("{run}: {:?}", String::from_utf8_lossy(out)));
                Some(format!("{name}: inconclusive: {}", runs.collect::<Vec<_>>().join("; ")))
            }
            Err(e) => Some(format!("{name}: {e}")),
        }
    });
    Ok((programs.len(), failures.into_iter().flatten().collect()))
}

/// How many programs are built and run at a time: C compilers take memory.
const AT_ONCE: usize = 4;

/// `f` of each of `items`, in order, [`AT_ONCE`] at a time.
pub fn side_by_side<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Relaxed);
            match items.get(i) {
                Some(item) => done.push((i, f(item))),
                None => return done,
            }
        }
    };
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_else(|e| resume_unwind(e))).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// The adversarial programs: a list literal of 10^5 elements, an `if`
/// chain of 10^4 branches and a `++` chain of 10^4 terms.
pub const ADVERSARIAL: [(Adversarial, usize); 3] =
    [(Adversarial::List, 100_000), (Adversarial::If, 10_000), (Adversarial::Append, 10_000)];

/// The shape of an adversarial program: one straight-line spine as long as it is given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Adversarial {
    /// `main` sums a list literal of `0 .. n`.
    List,
    /// `main` calls a function of an `if` chain of `n` branches with its last case.
    If,
    /// `main` appends `String.fromInt` of `0 .. n`.
    Append,
}

impl Adversarial {
    /// The program of size `n`, and its `.out`, computed here rather than by any stage.
    pub fn program(self, n: usize) -> (String, Vec<u8>) {
        let head = "module Main exposing (main)\n\n\nmain : String\nmain =\n";
        let numbers = (0..n).map(|i| i.to_string());
        let (src, out) = match self {
            Adversarial::List => {
                let items: Vec<String> = numbers.collect();
                let src = format!(
                    "{head}    String.fromInt (List.foldl (+) 0 [ {}\n    ])\n",
                    items.join("\n    , ")
                );
                (src, (n * n.saturating_sub(1) / 2).to_string())
            }
            Adversarial::If => {
                let mut src = format!("{head}    f {}\n\n\nf : Int -> String\nf n =\n    ", n - 1);
                for i in 0..n {
                    src.push_str(&format!("if n == {i} then\n        \"{i}\"\n\n    else "));
                }
                (src + "\"none\"\n", (n - 1).to_string())
            }
            Adversarial::Append => {
                let terms: Vec<String> =
                    numbers.clone().map(|i| format!("String.fromInt {i}")).collect();
                (format!("{head}    {}\n", terms.join("\n        ++ ")), numbers.collect())
            }
        };
        (src, format!("{out}\n").into_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printed(text: &str) -> Outcome {
        Outcome { output: text.as_bytes().to_vec(), trap: None }
    }

    fn trapped(trap: Trap) -> Outcome {
        Outcome { output: Vec::new(), trap: Some(trap) }
    }

    #[test]
    fn runs_agree_disagree_or_stop_at_a_limit() {
        let agree = agreement(&[("lowered", printed("1\n")), ("binary", printed("1\n"))]);
        assert_eq!(agree, Ok(Agreement::Agree(b"1\n".to_vec())));
        let differ = agreement(&[("lowered", printed("1\n")), ("binary", printed("2\n"))]);
        assert!(differ.is_err_and(|e| e.starts_with("the runs disagree")));
        let stack = agreement(&[("lowered", trapped(Trap::Stack)), ("binary", printed("2\n"))]);
        assert!(matches!(stack, Ok(Agreement::Inconclusive(_))), "{stack:?}");
    }

    #[test]
    fn an_interpreter_gap_is_neither_a_difference_nor_inconclusive() {
        let gap = trapped(Trap::Internal("no primitive".into()));
        for other in [printed("2\n"), trapped(Trap::Stack)] {
            let runs = [("monomorphic", gap.clone()), ("binary", other)];
            let got = agreement(&runs);
            let want = "an interpreter gap: monomorphic eval cannot run it: no primitive";
            assert_eq!(got, Err(want.to_owned()));
        }
    }
}

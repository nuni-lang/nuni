//! `nuni_parity`: the parity harness command line.
//!
//! Commands:
//! - `decode <file>`: decode an `.elmi` or `artifacts.dat` and print the normalized type of
//!   every exposed value, operator and constructor, one `Module.name : type` per line.
//! - `run --project <dir> [--through <phase>]`: compare nuni with elm 0.19.1 on one project.
//! - `conformance [<dir>]`: run the conformance tests (`tests/conformance` by default).
//! - `freeze [<dir>]`: write the oracle's answers into the conformance tests' headers.
//! - `bank <generator> <seed> <count>`: generate bank programs into `tests/bank/`.
//! - `spec-coverage`: check that every spec rule has a test and every cited rule exists.

use std::process::ExitCode;

use std::path::Path;

use nuni_base::Phase;
use nuni_parity::elmbin::{self, Aliases, DependencyInterface, Interface};
use nuni_parity::oracle::{Oracle, Variant};
use nuni_parity::record;
use nuni_suite::normtype::normalize;
use nuni_suite::runner::CHECKED_THROUGH;

/// Prints every exposed value, operator (`Basics.(+)`) and constructor of an open union.
fn print_values(module: &str, iface: &Interface) {
    let show = |t: &elmbin::Type| normalize(&elmbin::to_raw(t, Aliases::Expand));
    for (name, ann) in &iface.values {
        println!("{module}.{name} : {}", show(&ann.tipe));
    }
    for (op, b) in &iface.binops {
        println!("{module}.({op}) : {}", show(&b.annotation.tipe));
    }
    for (name, vis, u) in &iface.unions {
        if *vis != elmbin::UnionVis::Open {
            continue;
        }
        let home = elmbin::Canonical { pkg: iface.home.clone(), module: module.to_owned() };
        for c in &u.ctors {
            println!("{module}.{} : {}", c.name, show(&u.ctor_type(home.clone(), name, c)));
        }
    }
}

fn decode(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if path.ends_with(".elmo") {
        // Each top-level definition's Check R digest, with elm/core's operators (from the
        // oracle's home) as the operator targets.
        let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
        let home = oracle.ensure_elm_home().map_err(|e| e.to_string())?;
        let dat = std::fs::read(home.join("0.19.1/packages/elm/core/1.0.5/artifacts.dat"))
            .map_err(|e| format!("elm/core's artifacts.dat: {e}"))?;
        let targets =
            nuni_parity::elmo::artifacts_targets(&dat, "elm/core").map_err(|e| e.to_string())?;
        eprintln!("(only elm/core's operators count as operators here)");
        for d in nuni_parity::elmo::read_elmo(&bytes).map_err(|e| e.to_string())? {
            println!("{}: {}", d.global.name, nuni_parity::elmo::digest(&d, &targets));
        }
    } else if path.ends_with("artifacts.dat") {
        let (ifaces, _) = elmbin::read_artifacts_ifaces(&bytes).map_err(|e| e.to_string())?;
        for (module, d) in &ifaces {
            if let DependencyInterface::Public(iface) = d {
                print_values(module, iface);
            }
        }
    } else {
        let iface = elmbin::read_elmi(&bytes).map_err(|e| e.to_string())?;
        // Elm names `.elmi` files by hyphenated module name (`Foo-Bar.elmi` is `Foo.Bar`).
        let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("?");
        print_values(&stem.replace('-', "."), &iface);
    }
    Ok(())
}

const USAGE: &str = "usage:
  nuni_parity decode <file.elmi|file.elmo|artifacts.dat>
  nuni_parity run --project <dir> [--through <phase>] [--elm-home <dir>]
  nuni_parity conformance [<dir>]
  nuni_parity freeze [<dir>]
  nuni_parity bank types|names|mutants <seed> <count>
  nuni_parity spec-coverage
  nuni_parity corpus snapshot|solve|fetch|build|report [--jobs N] [--retry] [--variant V]
  nuni_parity corpus check [--through <phase>] [--stripped]
  nuni_parity negative check [--jobs N] [--spec FILE] [--record-mutants]
  nuni_parity self-snapshot record [--jobs N] [--refreeze-fuzz]
  nuni_parity self-snapshot record --baseline-only [--jobs N] [--set S]...
  nuni_parity self-snapshot check [--jobs N] [--set S]...
  nuni_parity bench parse
  nuni_parity bench oracle-phases <name@version>...
  nuni_parity bench setup [--nuni PATH]
  nuni_parity bench [--project NAME] [--nuni PATH]
  nuni_parity unicode-oracle
  nuni_parity unicode-tables <unicode-version> [--write]

decode prints one `Module.name : type` line per exposed value, operator (`Basics.(+)`) and
constructor. Types are normalized: constructors are qualified as `package:Module.Name`
(`elm/core:Basics.Int`), variables are numbered in order of appearance with their class
(`t0`, `number0`, `comparable1`), record fields are sorted and aliases expanded.

run checks <dir> (an Elm project with an elm.json) with nuni and with elm 0.19.1, which the
harness downloads, verifies and runs offline itself. --through stops the comparison after a
phase: syntax, imports, names, types, patterns or main (the default); a rejection in a later
phase counts as accept on both sides. The parity records (JSON lines) go to the directory it
prints. The cache lives in $NUNI_CACHE (default ~/.cache/nuni): oracle/ holds Elm's cached
outputs, records/ the records, elm-home/ Elm's isolated package cache.
--elm-home gives both sides another package home (bench's, for mega).

bank writes programs 0..<count> of <seed> into tests/bank/<generator>/<seed>-<n>/, judging
each with nuni and Elm first: a program Elm cannot judge or a ledger rule touches is dropped,
one where they disagree is written and listed. `freeze tests/bank` then writes their headers.

conformance runs every test under <dir> (default tests/conformance) against nuni and Elm;
spec-coverage checks docs/spec against tests/conformance. Without arguments both read paths
relative to the current directory, so run them from the repository root.

corpus pins and builds the parity corpus (run from the repository root, in order):
snapshot fetches the package registry into parity/all-packages.json; solve picks the newest
version of every package that admits elm 0.19.1 and solves its dependencies as Elm does; fetch
downloads and verifies every needed version into $NUNI_CACHE/corpus; build runs elm 0.19.1 on
each member offline, in a private ELM_HOME holding exactly its solved versions (2 at a time;
--retry re-judges members that earlier builds excluded);
report prints the yield; check compares nuni with every member's cached build, through
--through (default: the last phase nuni checks, with the types too, from the rewrite-exposing builds;
--stripped checks the annotation-stripped corpus against its two builds). negative check judges the negative suite in
parity/negative.toml (elm-format's test files, the conformance tests, corpus mutants in four
strata) and compares nuni's verdicts with it through the last phase nuni checks. Its mutants
are pinned by parity/mutants.toml: a run stops (exit 2) if any differs, unless --spec names
another manifest; --record-mutants rewrites the pins (a stated change). Results are recorded in parity/corpus.toml; re-runs skip what is done.

self-snapshot (run from the repository root; architecture D21) records everything nuni outputs
on fixed inputs: the sets conformance, bank, adversarial, negative, corpus, stripped and fuzz
(a copy of two fuzz corpora frozen under $NUNI_CACHE/snapshot/fuzz). record needs a clean tree
at the commit to record; it writes parity/snapshot.toml (one digest per set and project) and the
store target/self-snapshot/<baseline>/ (per-module digests, and entries for the sets of at most
1 GiB), keeping the previous baseline's store; --refreeze-fuzz takes a new frozen copy (a stated
change). --baseline-only rebuilds the baseline's store with the baseline's own build, in a
worktree. check records the current tree and lists each difference: the differing modules, the
first 20 with their changed entries (for a set kept as digests only, the baseline's entries come
from the baseline's own build in a worktree): exit 0 clean, 1 a difference, 2 something could
not be judged.

bench (run from the repository root) is the speed and memory gate of parity/bench.toml: every
pinned elm release and nuni (--nuni, default target/release/nuni, a release build) check each
project cold and offline, at default threads and on one; it prints medians, spreads and peak
memory, and per project the ratio to the fastest release. Exit 0 when every gate project is
at least 10x faster with less memory, 1 when one is not, 3 when a batch had to run with the
load above max_load. bench setup prepares it first, once per corpus snapshot, under
$NUNI_CACHE/bench: the releases, a work copy of each project pinned to its solution, one
package home per (tool, project) (each release fills its own online, once), and nuni's
recorded output. bench parse exits 1 below 1M lines/s.

Exit codes: 0 everything matched; 1 a mismatch (or, for spec-coverage, a problem); 2 nothing
mismatched but something could not be compared (excluded, limit, internal, oracle failure,
no tests), or the command could not run (usage, a missing path, a bad elm.json).";

fn print_report(label: &str, r: &nuni_parity::run::Report) {
    for m in &r.mismatches {
        println!("MISMATCH {label}: {m}");
    }
    for n in &r.not_comparable {
        println!("NOT COMPARED {label}: {n}");
    }
    for f in &r.first_error_differs {
        println!("FIRST ERROR {label}: {f}");
    }
    for u in &r.unjudged {
        println!("UNJUDGED {label}: {u}");
    }
    for i in &r.internal {
        println!("INTERNAL {label}: {i}");
    }
    println!(
        "{label}: {} matched, {} mismatched, {} internal errors, {} not compared, {} unjudged, {} first-error positions differ (metric)",
        r.matched,
        r.mismatches.len(),
        r.internal.len(),
        r.not_comparable.len(),
        r.unjudged.len(),
        r.first_error_differs.len()
    );
    println!("{label}: {}", r.first_errors);
}

/// Writes both sides' records and returns their directory.
fn write_records(
    oracle: &Oracle,
    r: &nuni_parity::run::Report,
) -> Result<Option<std::path::PathBuf>, String> {
    let Some(first) = r.oracle.first().or(r.nuni.first()) else { return Ok(None) };
    let dir = oracle.root.join("records").join(first.project.replace(['/', ':', '@'], "_"));
    for (name, recs) in [("oracle.jsonl", &r.oracle), ("nuni.jsonl", &r.nuni)] {
        let mut buf = Vec::new();
        record::write_jsonl(&mut buf, recs).map_err(|e| e.to_string())?;
        // A reader never sees a partial file.
        nuni_parity::corpus::fetch::write_atomic(&dir.join(name), &buf)?;
    }
    Ok(Some(dir))
}

/// `run`'s options after the project: `--through PHASE` and `--elm-home DIR`.
fn run_args(rest: &[&str]) -> Result<(Phase, Option<std::path::PathBuf>), String> {
    let (mut through, mut home) = (CHECKED_THROUGH, None);
    let mut seen: Vec<&str> = Vec::new();
    let mut it = rest.iter();
    while let Some(&a) = it.next() {
        let repeated = seen.contains(&a);
        seen.push(a);
        match a {
            "--through" | "--elm-home" if repeated => {
                return Err(format!("run: {a} given twice\n{USAGE}"));
            }
            "--through" => {
                let p = it.next().ok_or("--through needs a phase")?;
                through = Phase::parse(p).ok_or_else(|| {
                    format!(
                        "unknown phase {p:?}; the phases are {}",
                        Phase::ALL.map(Phase::as_str).join(", ")
                    )
                })?;
            }
            "--elm-home" => {
                // Absolute: Elm runs in a work directory of its own, and the cache keys on it.
                let d = it.next().ok_or("--elm-home needs a directory")?;
                home = Some(std::fs::canonicalize(d).map_err(|e| format!("{d}: {e}"))?);
            }
            _ => return Err(format!("run: unknown argument {a:?}\n{USAGE}")),
        }
    }
    Ok((through, home))
}

fn run(dir: &str, through: Phase, elm_home: Option<std::path::PathBuf>) -> Result<u8, String> {
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    let hooks = nuni_parity::run::Hooks { elm_home, ..Default::default() };
    let report = nuni_base::on_big_stack(|| {
        nuni_parity::run::run_project(&oracle, Path::new(dir), through, &hooks)
    })
    .map_err(|e| e.to_string())?;
    let records = write_records(&oracle, &report)?;
    print_report(dir, &report);
    if let Some(records) = records {
        println!("records: {}", records.display());
    }
    Ok(report.exit_code())
}

fn existing(path: &str) -> Result<&Path, String> {
    let p = Path::new(path);
    if p.exists() { Ok(p) } else { Err(format!("{path}: no such file or directory")) }
}

fn conformance(dir: &str) -> Result<u8, String> {
    existing(dir)?;
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    let outcomes = nuni_base::on_big_stack(|| {
        nuni_parity::conformance::run_all(
            &oracle,
            Path::new(dir),
            CHECKED_THROUGH,
            &Default::default(),
        )
    })?;
    let mut code = 0;
    for o in &outcomes {
        print_report(&o.name, &o.report);
        code = code.max(o.report.exit_code());
    }
    if outcomes.is_empty() {
        return Err(format!("{dir}: no conformance tests"));
    }
    let mut fired: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for id in outcomes.iter().flat_map(|o| &o.report.ledger_fired) {
        *fired.entry(id.as_str()).or_default() += 1;
    }
    for (id, n) in fired {
        println!("ledger {id}: fired {n} time{}", if n == 1 { "" } else { "s" });
    }
    println!("{} conformance tests, exit {code}", outcomes.len());
    Ok(code)
}

fn bank(generator: &str, seed: &str, count: &str) -> Result<u8, String> {
    let g = nuni_suite::bank::Generator::of_name(generator)
        .ok_or_else(|| format!("unknown generator {generator:?}\n{USAGE}"))?;
    let number = |s: &str| s.parse::<u64>().map_err(|_| format!("not a number: {s:?}\n{USAGE}"));
    let (seed, count) = (number(seed)?, number(count)?);
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    let made = nuni_base::on_big_stack(|| {
        nuni_parity::bank::make(&oracle, Path::new("."), g, seed, count)
    })?;
    for d in &made.dropped {
        println!("DROPPED {d}");
    }
    for m in &made.mismatches {
        println!("MISMATCH {m}");
    }
    println!(
        "bank: {} written, {} kept, {} dropped, {} with mismatches",
        made.written,
        made.kept,
        made.dropped.len(),
        made.mismatches.len()
    );
    Ok(u8::from(!made.mismatches.is_empty()))
}

fn freeze(dir: &str) -> Result<u8, String> {
    existing(dir)?;
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    let f = nuni_base::on_big_stack(|| {
        nuni_parity::conformance::freeze(&oracle, Path::new(dir), CHECKED_THROUGH)
    })?;
    for s in &f.skipped {
        println!("SKIPPED {s}");
    }
    for h in &f.held {
        println!("HELD {h}");
    }
    for r in &f.refused {
        println!("REFUSED {r}");
    }
    println!(
        "freeze: {} lines written into {} tests, {} skipped, {} refused",
        f.lines,
        f.tests,
        f.skipped.len(),
        f.refused.len()
    );
    Ok(u8::from(!f.refused.is_empty()))
}

fn spec_coverage(spec: &str, tests: &str) -> Result<u8, String> {
    existing(spec)?;
    existing(tests)?;
    let problems = nuni_parity::conformance::spec_coverage(Path::new(spec), Path::new(tests))?;
    for p in &problems {
        println!("{p}");
    }
    println!("spec coverage: {} problems", problems.len());
    Ok(u8::from(!problems.is_empty()))
}

/// `corpus <step> [--jobs N] [--retry]`, from the repository root.
fn corpus(step: &str, rest: &[&str]) -> Result<u8, String> {
    let (mut jobs, mut retry, mut through) = (None, false, CHECKED_THROUGH);
    let mut variant = Variant::Pristine;
    let mut stripped = false;
    let mut args = rest.iter();
    while let Some(a) = args.next() {
        match *a {
            "--through" if step == "check" => {
                let p = args.next().ok_or(USAGE)?;
                through = Phase::parse(p).ok_or_else(|| format!("unknown phase {p:?}"))?;
            }
            "--stripped" if step == "check" => stripped = true,
            "--jobs" if step != "check" => {
                let n = args.next().ok_or(USAGE)?;
                jobs = Some(n.parse::<usize>().map_err(|_| format!("bad --jobs {n:?}"))?);
            }
            "--retry" if step == "build" => retry = true,
            "--variant" if step == "build" => {
                let v = args.next().ok_or(USAGE)?;
                variant = Variant::parse(v).ok_or_else(|| format!("unknown variant {v:?}"))?;
            }
            _ => return Err(USAGE.to_owned()),
        }
    }
    existing("parity")?;
    let c = corpus_here()?;
    let out = match step {
        "snapshot" => c.snapshot()?,
        "solve" => c.solve(jobs.unwrap_or(8))?,
        "fetch" => c.fetch(jobs.unwrap_or(8))?,
        "build" if variant == Variant::Pristine => c.build(jobs.unwrap_or(2), retry)?,
        // Fresh builds of a whole variant: one at a time by default (each can take 3 GiB).
        "build" => c.build_variant(variant, jobs.unwrap_or(1))?,
        "report" => c.report()?,
        "check" => {
            let hooks = env_hooks();
            let (out, code) = c.check(through, stripped, &hooks)?;
            print!("{out}");
            return Ok(code);
        }
        _ => return Err(USAGE.to_owned()),
    };
    println!("{}", out.trim_end());
    Ok(0)
}

/// `negative check [--jobs N] [--spec FILE]`: the negative suite (`parity/negative.toml`,
/// or another manifest of the same form, such as fresh seeds for mutation fuzzing), from the
/// repository root.
fn negative_check(rest: &[&str]) -> Result<u8, String> {
    let (mut jobs, mut spec_path, mut record) = (2, None, false);
    let mut args = rest.iter();
    while let Some(&a) = args.next() {
        match a {
            "--jobs" => {
                let n = args.next().ok_or(USAGE)?;
                jobs = n.parse::<usize>().map_err(|_| format!("bad --jobs {n:?}"))?;
            }
            "--spec" => spec_path = Some(*args.next().ok_or(USAGE)?),
            "--record-mutants" => record = true,
            _ => return Err(USAGE.to_owned()),
        }
    }
    // The committed suite's mutants are pinned (plan E1); another spec's (mutation fuzzing's
    // fresh seeds) are not.
    let pinned = spec_path.is_none();
    let spec_path = spec_path.unwrap_or("parity/negative.toml");
    let text = std::fs::read_to_string(spec_path)
        .map_err(|e| format!("{spec_path}: {e} (run from the repository root)"))?;
    let spec = nuni_parity::corpus::negative::parse_spec(&text)?;
    let c = corpus_here()?;
    if record {
        if !pinned {
            return Err("--record-mutants pins parity/negative.toml's mutants only".into());
        }
        let members = c.mutable_members()?;
        let generated = nuni_parity::corpus::negative::suite_mutants(&members, &spec)?;
        let text = nuni_parity::corpus::negative::render_mutant_manifest(&generated)?;
        let path = nuni_parity::corpus::negative::MUTANT_MANIFEST;
        nuni_parity::corpus::fetch::write_atomic(Path::new(path), text.as_bytes())?;
        println!("pinned {} mutants in {path}", generated.len());
        return Ok(0);
    }
    let hooks = env_hooks();
    let (out, code) = c.negative_check(&spec, pinned, jobs, &hooks)?;
    print!("{out}");
    Ok(code)
}

/// `self-snapshot record|check`, from the repository root.
fn self_snapshot(step: &str, rest: &[&str]) -> Result<u8, String> {
    use nuni_parity::selfsnap::{self, Set};
    let (mut jobs, mut sets, mut refreeze, mut baseline_only) = (4, Vec::new(), false, false);
    // Both internal steps take the manifest's path: `record --into-store <manifest>` and
    // `entries <manifest>`.
    let (mut manifest, mut projects) = (None, Vec::new());
    let mut args = rest.iter();
    while let Some(&a) = args.next() {
        match a {
            "--jobs" => {
                let n = args.next().ok_or(USAGE)?;
                jobs = n.parse::<usize>().map_err(|_| format!("bad --jobs {n:?}"))?;
            }
            "--set" => {
                let n = args.next().ok_or(USAGE)?;
                sets.push(Set::parse(n).ok_or_else(|| format!("unknown set {n:?}"))?);
            }
            "--refreeze-fuzz" if step == "record" => refreeze = true,
            "--baseline-only" if step == "record" => baseline_only = true,
            // The baseline's side of `--baseline-only` (internal).
            "--into-store" if step == "record" => manifest = Some(*args.next().ok_or(USAGE)?),
            // The baseline's side of a drill-down (internal): `entries <manifest> --set S
            // --project P…`.
            "--project" if step == "entries" => projects.push(*args.next().ok_or(USAGE)?),
            m if step == "entries" && manifest.is_none() => manifest = Some(m),
            _ => return Err(USAGE.to_owned()),
        }
    }
    existing("parity")?;
    let run = selfsnap::Run {
        repo: std::path::PathBuf::from("."),
        cache: nuni_parity::oracle::default_cache_root().map_err(|e| e.to_string())?,
        corpus: corpus_here().ok(),
        jobs,
        sets,
    };
    let out = match (step, manifest) {
        ("check", None) => {
            let (out, code) = selfsnap::check(run);
            print!("{out}");
            return Ok(code);
        }
        ("record", Some(manifest)) => selfsnap::record_into_store(run, Path::new(manifest))?,
        ("entries", Some(manifest)) => {
            selfsnap::print_entries(run, Path::new(manifest), &projects)?
        }
        ("record", None) if baseline_only => selfsnap::rebuild_store(run)?,
        ("record", None) if run.sets.is_empty() => selfsnap::record(run, refreeze)?,
        _ => return Err(USAGE.to_owned()),
    };
    print!("{out}");
    Ok(0)
}

/// `bench parse`: lex and parse every corpus module in memory on one thread.
fn bench_parse() -> Result<u8, String> {
    let c = corpus_here()?;
    let (report, fast_enough) = c.bench_parse(5)?;
    print!("{report}");
    Ok(if fast_enough { 0 } else { 1 })
}

/// `bench setup` and `bench`'s options: `--nuni PATH` (default `target/release/nuni`) and,
/// for `bench`, `--project NAME`.
fn bench_options<'a>(rest: &[&'a str], project: bool) -> Result<(String, Option<&'a str>), String> {
    let (mut nuni, mut only) = ("target/release/nuni".to_owned(), None);
    let mut it = rest.iter();
    while let Some(&a) = it.next() {
        match a {
            "--nuni" => nuni = it.next().ok_or("--nuni needs a path")?.to_string(),
            "--project" if project => only = Some(*it.next().ok_or("--project needs a name")?),
            _ => return Err(format!("bench: unknown argument {a:?}\n{USAGE}")),
        }
    }
    Ok((nuni, only))
}

fn bench_spec() -> Result<nuni_parity::corpus::gate::Spec, String> {
    let text = std::fs::read_to_string("parity/bench.toml")
        .map_err(|e| format!("parity/bench.toml: {e} (run bench from the repository root)"))?;
    nuni_parity::corpus::gate::parse_spec(&text)
}

/// `bench setup`: the releases, work copies, homes and nuni's records.
fn bench_setup(rest: &[&str]) -> Result<u8, String> {
    let (nuni, _) = bench_options(rest, false)?;
    print!("{}", corpus_here()?.bench_setup(&bench_spec()?, std::path::Path::new(&nuni))?);
    Ok(0)
}

/// `bench`: the speed and memory gate (exit 0 pass, 1 fail, 3 measured under load).
fn bench(rest: &[&str]) -> Result<u8, String> {
    let (nuni, only) = bench_options(rest, true)?;
    let (report, code) = corpus_here()?.bench(&bench_spec()?, std::path::Path::new(&nuni), only)?;
    print!("{report}");
    Ok(code)
}

/// `bench oracle-phases <member>…`: the oracle phase profile of corpus members.
fn oracle_phases(keys: &[&str]) -> Result<u8, String> {
    let c = corpus_here()?;
    let keys: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
    print!("{}", c.phase_profile(&keys)?);
    Ok(0)
}

/// The corpus of the repository in the current directory, with the oracle from the environment.
fn corpus_here() -> Result<nuni_parity::corpus::Corpus, String> {
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    let cache = oracle.root.join("corpus");
    Ok(nuni_parity::corpus::Corpus { repo: std::path::PathBuf::from("."), cache, oracle })
}

/// The test hooks the environment asks for: `NUNI_PARITY_INJECT_INTERNAL=<module>`.
fn env_hooks() -> nuni_parity::run::Hooks {
    nuni_parity::run::Hooks {
        inject_internal: std::env::var("NUNI_PARITY_INJECT_INTERNAL").ok(),
        ..Default::default()
    }
}

/// `unicode-oracle`: the oracle's identifier classes for every non-ASCII code point.
fn unicode_oracle() -> Result<u8, String> {
    use nuni_parity::unicode::{Class, oracle_bits};
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    for class in Class::ALL {
        let b = oracle_bits(&oracle, class)?;
        println!(
            "{class:?}: {} code points",
            b.ranges().iter().map(|(l, h)| h - l + 1).sum::<u32>()
        );
    }
    Ok(0)
}

/// `unicode-tables <version> [--write]`: compares the UCD `version` with the oracle and, with
/// `--write`, writes the lexer's tables (only when they agree).
fn unicode_tables(version: &str, write: bool) -> Result<u8, String> {
    use nuni_parity::unicode::{
        Class, cached_oracle_bits, categories, diff, from_categories, render_tables,
    };
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    let path = oracle.root.join("unicode").join(format!("UnicodeData-{version}.txt"));
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(_) => {
            let url = format!("https://www.unicode.org/Public/{version}/ucd/UnicodeData.txt");
            let b = nuni_parity::corpus::fetch::get(&url)?;
            nuni_parity::corpus::fetch::write_atomic(&path, &b)?;
            b
        }
    };
    let sha = nuni_parity::oracle::sha256_hex(&bytes);
    let cats = categories(std::str::from_utf8(&bytes).map_err(|e| e.to_string())?)?;
    let mut sets = Vec::new();
    let mut agree = true;
    for class in Class::ALL {
        let ucd = from_categories(&cats, class);
        match cached_oracle_bits(&oracle.root, class) {
            Some(o) => {
                let d = diff(&ucd, &o);
                println!("{class:?}: {} differences from the oracle", d.len());
                for (cp, in_ucd) in d.iter().take(5) {
                    println!("  U+{cp:04X}: UCD {in_ucd}, oracle {}", !in_ucd);
                }
                agree &= d.is_empty();
            }
            None => {
                println!("{class:?}: no oracle bits (run `unicode-oracle`)");
                agree = false;
            }
        }
        sets.push((class, ucd));
    }
    println!("UnicodeData {version}: sha256 {sha}");
    if write {
        if (version, sha.as_str()) != nuni_parity::unicode::PINNED_UCD {
            return Err(format!(
                "only the pinned UCD {:?} may be written",
                nuni_parity::unicode::PINNED_UCD
            ));
        }
        if !agree {
            return Err("the tables disagree with the oracle; not written".into());
        }
        let source = format!(
            "Unicode {version} UnicodeData.txt (sha256 {sha}), equal to elm 0.19.1's verdicts on every non-ASCII code point"
        );
        std::fs::write("crates/nuni_syntax/src/unicode_tables.rs", render_tables(&source, &sets))
            .map_err(|e| e.to_string())?;
        println!("wrote crates/nuni_syntax/src/unicode_tables.rs");
    }
    Ok(u8::from(!agree))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--help" | "-h" | "help"] => {
            println!("{USAGE}");
            Ok(0)
        }
        ["decode", path] => nuni_base::on_big_stack(|| decode(path)).map(|()| 0),
        ["run", "--project", dir, rest @ ..] => {
            run_args(rest).and_then(|(through, home)| run(dir, through, home))
        }
        ["conformance"] => conformance("tests/conformance"),
        ["conformance", dir] => conformance(dir),
        ["freeze"] => freeze("tests/conformance"),
        ["freeze", dir] => freeze(dir),
        ["bank", generator, seed, count] => bank(generator, seed, count),
        ["spec-coverage"] => spec_coverage("docs/spec", "tests/conformance"),
        ["corpus", step, rest @ ..] => corpus(step, rest),
        ["negative", "check", rest @ ..] => negative_check(rest),
        ["self-snapshot", step, rest @ ..] => self_snapshot(step, rest),
        ["bench", "parse"] => bench_parse(),
        ["bench", "setup", rest @ ..] => bench_setup(rest),
        ["bench-exec", timeout, stdout, cmd @ ..] => {
            nuni_parity::corpus::gate::exec::main(timeout, stdout, cmd)
        }
        ["bench", "oracle-phases", keys @ ..] if !keys.is_empty() => oracle_phases(keys),
        ["bench", rest @ ..] => bench(rest),
        ["unicode-oracle"] => unicode_oracle(),
        ["unicode-tables", version] => unicode_tables(version, false),
        ["unicode-tables", version, "--write"] => unicode_tables(version, true),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("nuni_parity: {e}");
            // 1 is reserved for a real mismatch.
            ExitCode::from(2)
        }
    }
}

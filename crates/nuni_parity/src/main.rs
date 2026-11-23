//! `nuni_parity`: the parity harness command line.
//!
//! Commands:
//! - `decode <file>`: decode an `.elmi` or `artifacts.dat` and print the normalized type of
//!   every exposed value, operator and constructor, one `Module.name : type` per line.
//! - `run --project <dir> [--through <phase>]`: compare nuni with elm 0.19.1 on one project.
//! - `conformance [<dir>]`: run the conformance tests (`tests/conformance` by default).
//! - `spec-coverage`: check that every spec rule has a test and every cited rule exists.

use std::process::ExitCode;

use std::path::Path;

use nuni_base::Phase;
use nuni_parity::elmbin::{self, Aliases, DependencyInterface, Interface};
use nuni_parity::normtype::normalize;
use nuni_parity::oracle::Oracle;
use nuni_parity::record;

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
    if path.ends_with("artifacts.dat") {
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
  nuni_parity decode <file.elmi|artifacts.dat>
  nuni_parity run --project <dir> [--through <phase>]
  nuni_parity conformance [<dir>]
  nuni_parity spec-coverage

run exits 0 when everything matched, 1 on any mismatch, 2 when nothing mismatched but some
records could not be compared (excluded, limit, internal, oracle failure).";

fn print_report(label: &str, r: &nuni_parity::run::Report) {
    for m in &r.mismatches {
        println!("MISMATCH {label}: {m}");
    }
    for n in &r.not_comparable {
        println!("NOT COMPARED {label}: {n}");
    }
    println!(
        "{label}: {} matched, {} mismatched, {} not compared, {} first-error positions differ (metric)",
        r.matched,
        r.mismatches.len(),
        r.not_comparable.len(),
        r.first_error_differs
    );
}

fn write_records(oracle: &Oracle, r: &nuni_parity::run::Report) -> Result<(), String> {
    let Some(first) = r.oracle.first().or(r.nuni.first()) else { return Ok(()) };
    let dir = oracle.root.join("records").join(first.project.replace(['/', ':', '@'], "_"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, recs) in [("oracle.jsonl", &r.oracle), ("nuni.jsonl", &r.nuni)] {
        let mut buf = Vec::new();
        record::write_jsonl(&mut buf, recs).map_err(|e| e.to_string())?;
        // Stage beside the destination and rename, so a reader never sees a partial file.
        let staged = dir.join(format!(".{name}.stage-{}", std::process::id()));
        std::fs::write(&staged, buf).map_err(|e| e.to_string())?;
        std::fs::rename(&staged, dir.join(name)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn run(dir: &str, through: Phase) -> Result<u8, String> {
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    let report = nuni_base::on_big_stack(|| {
        nuni_parity::run::run_project(&oracle, Path::new(dir), through, &Default::default())
    })
    .map_err(|e| e.to_string())?;
    write_records(&oracle, &report)?;
    print_report(dir, &report);
    Ok(report.exit_code())
}

fn conformance(dir: &str) -> Result<u8, String> {
    let oracle = Oracle::from_env().map_err(|e| e.to_string())?;
    let outcomes = nuni_base::on_big_stack(|| {
        nuni_parity::conformance::run_all(&oracle, Path::new(dir), Phase::Types)
    })?;
    let mut code = 0;
    for o in &outcomes {
        print_report(&o.name, &o.report);
        code = code.max(o.report.exit_code());
    }
    println!("{} conformance tests, exit {code}", outcomes.len());
    Ok(code)
}

fn spec_coverage(spec: &str, tests: &str) -> Result<u8, String> {
    let problems = nuni_parity::conformance::spec_coverage(Path::new(spec), Path::new(tests))?;
    for p in &problems {
        println!("{p}");
    }
    println!("spec coverage: {} problems", problems.len());
    Ok(u8::from(!problems.is_empty()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["decode", path] => nuni_base::on_big_stack(|| decode(path)).map(|()| 0),
        ["run", "--project", dir] => run(dir, Phase::Types),
        ["run", "--project", dir, "--through", p] => match Phase::parse(p) {
            Some(phase) => run(dir, phase),
            None => Err(format!("unknown phase {p:?}")),
        },
        ["conformance"] => conformance("tests/conformance"),
        ["conformance", dir] => conformance(dir),
        ["spec-coverage"] => spec_coverage("docs/spec", "tests/conformance"),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("nuni_parity: {e}");
            ExitCode::FAILURE
        }
    }
}

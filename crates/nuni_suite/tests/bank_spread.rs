//! The bank as frozen (architecture: Program bank): each generator's programs spread over the
//! oracle's verdicts, at least 15% of its `Main` modules accepted and 15% rejected in its
//! phases (`types`: Types; `names`: Imports or Names; `mutants`: any), and the bank holds at
//! most 5,000 programs and 20 MB. Every program is its generator's output for its seed and
//! number (headers aside), so the bank can be extended by a larger count.

use std::path::{Path, PathBuf};

use nuni_base::Phase;
use nuni_suite::bank::Generator;
use nuni_suite::header::{self, Expect};

fn bank() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/bank")
}

/// The frozen verdict of each program's `Main` under `generator`.
fn verdicts(generator: &str) -> Vec<Expect> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(bank().join(generator)).unwrap().flatten() {
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let main = std::fs::read_to_string(e.path().join("src/Main.nuni")).unwrap();
        let h = header::parse(&main[..header::block_len(&main)]).unwrap();
        out.push(h.expect.expect("frozen"));
    }
    out
}

#[test]
fn each_generator_spreads_over_verdicts() {
    let phases: [(&str, &[Phase]); 3] = [
        ("types", &[Phase::Types]),
        ("names", &[Phase::Imports, Phase::Names]),
        ("mutants", &Phase::ALL),
    ];
    for (generator, targeted) in phases {
        let v = verdicts(generator);
        let share = |f: &dyn Fn(&Expect) -> bool| {
            100.0 * v.iter().filter(|e| f(e)).count() as f64 / v.len() as f64
        };
        let accepted = share(&|e| *e == Expect::Accept);
        let rejected = share(&|e| matches!(e, Expect::Reject(p) if targeted.contains(p)));
        assert!(accepted >= 15.0, "{generator}: {accepted:.1}% accepted");
        assert!(rejected >= 15.0, "{generator}: {rejected:.1}% rejected in its phases");
    }
}

#[test]
fn the_bank_is_within_its_size() {
    fn walk(dir: &Path, bytes: &mut u64) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, bytes);
            } else {
                *bytes += e.metadata().unwrap().len();
            }
        }
    }
    let programs: usize = ["types", "names", "mutants"]
        .iter()
        .map(|g| std::fs::read_dir(bank().join(g)).unwrap().count())
        .sum();
    let mut bytes = 0;
    walk(&bank(), &mut bytes);
    assert!(programs <= 5_000, "{programs} programs");
    assert!(bytes <= 20 << 20, "{bytes} bytes");
}

#[test]
fn each_program_is_its_generators_output() {
    for g in Generator::ALL {
        for e in std::fs::read_dir(bank().join(g.name())).unwrap().flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if id.starts_with('.') {
                continue;
            }
            let (seed, n) = id.split_once('-').expect("<seed>-<n>");
            let program = g.program(seed.parse().unwrap(), n.parse().unwrap());
            for (path, text) in &program.modules {
                let file = std::fs::read_to_string(e.path().join("src").join(path)).unwrap();
                assert_eq!(header::strip(&file), text, "{}/{id}/{path}", g.name());
            }
        }
    }
}

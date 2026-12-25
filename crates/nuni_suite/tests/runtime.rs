//! The runtime's own C tests (`runtime/tests/`, `language.md` Part IV): each `.c` file,
//! compiled after the runtime, agrees with its `.out` under both profiles, the sanitized one
//! with LeakSanitizer looking for leaks.

use std::path::{Path, PathBuf};

use nuni::toolchain::Profile;
use nuni_suite::backend::{compiled, render};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_runtime_test_agrees_with_its_out_file() {
    let dir = repo().join("runtime/tests");
    let mut tests: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("runtime/tests")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "c"))
        .collect();
    tests.sort();
    assert!(!tests.is_empty(), "no runtime tests");
    let mut failures = Vec::new();
    for test in &tests {
        let name = test.file_stem().expect("a stem").to_string_lossy().into_owned();
        let source = std::fs::read_to_string(test).expect("the test");
        let want = std::fs::read(test.with_extension("out")).expect("its .out");
        let c = format!("{}{source}", nuni_c::RUNTIME.concat());
        for profile in [Profile::Normal, Profile::Sanitize] {
            let builds = repo().join("target/nuni-run/runtime").join(&name);
            match compiled(&c, &builds, profile) {
                Ok(outcome) if render(&outcome) == want => {}
                Ok(outcome) => failures.push(format!(
                    "{name} ({profile:?}):\n  got  {:?}\n  want {:?}",
                    String::from_utf8_lossy(&render(&outcome)),
                    String::from_utf8_lossy(&want)
                )),
                Err(e) => failures.push(format!("{name} ({profile:?}): {e}")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

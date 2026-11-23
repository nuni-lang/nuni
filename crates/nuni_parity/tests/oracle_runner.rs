//! The oracle runner against the real elm 0.19.1: verdicts, decoding of produced `.elmi`,
//! the content-addressed cache, failures that must not be cached, interrupted writes, and
//! concurrent cold runs.
//!
//! Needs Linux x86-64, `unshare -rn`, network for the first binary download, and
//! `~/.elm/0.19.1`. Elsewhere it skips visibly; `NUNI_REQUIRE_ORACLE=1` makes a skip fail.

use std::path::{Path, PathBuf};

use nuni_parity::elmbin::{self, Aliases};
use nuni_parity::normtype::normalize;
use nuni_parity::oracle::{Oracle, OracleError, Variant, platform_supported, unshare_available};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity-fixtures")
}

/// An oracle rooted in this test binary's scratch area, or `None` (with a visible skip).
fn oracle(name: &str) -> Option<Oracle> {
    // Skipping is allowed only off Linux x86-64; there, a missing `unshare` is a failure.
    if !platform_supported() {
        assert!(
            !nuni_parity::oracle_required_env(),
            "NUNI_REQUIRE_ORACLE=1 but the oracle needs Linux x86-64"
        );
        eprintln!("SKIPPED: the elm 0.19.1 oracle needs Linux x86-64");
        return None;
    }
    assert!(unshare_available(), "`unshare -rn` must work on Linux x86-64 for the offline oracle");
    Some(Oracle::new(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name)))
}

/// Published cache entries (stages are dot-prefixed and never count).
fn published(root: &Path) -> Vec<PathBuf> {
    entries(root)
        .into_iter()
        .filter(|p| {
            !p.file_name().unwrap().to_string_lossy().starts_with('.')
                && p.join("outcome.json").exists()
        })
        .collect()
}

fn entries(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(bins) = std::fs::read_dir(root.join("oracle")) else { return out };
    for b in bins.flatten() {
        for e in std::fs::read_dir(b.path()).into_iter().flatten().flatten() {
            out.push(e.path());
        }
    }
    out.sort();
    out
}

#[test]
fn accepted_module_yields_decodable_elmi() {
    let Some(o) = oracle("shared") else { return };
    let dir = fixtures().join("m1-literals");
    let out = o.run(&dir, Variant::RewriteExposing, &["src/Main.elm".into()]).expect("oracle run");
    assert_eq!(out.exit, 0, "report: {}", out.report);
    let bytes = out.elmi.get("Main.elmi").expect("Main.elmi produced");
    let iface = nuni_parity::on_big_stack(|| elmbin::read_elmi(bytes)).expect("decodes");
    let types: Vec<(String, String)> = iface
        .values
        .iter()
        .map(|(n, a)| (n.clone(), normalize(&elmbin::to_raw(&a.tipe, Aliases::Expand)).to_string()))
        .collect();
    assert_eq!(
        types,
        [("f".to_owned(), "t0 -> t0".to_owned()), ("x".to_owned(), "number0".to_owned())]
    );
    // The second run is served from the cache.
    let again =
        o.run(&dir, Variant::RewriteExposing, &["src/Main.elm".into()]).expect("cached run");
    assert!(again.cached, "second run must be a cache hit");
    assert_eq!(again.elmi, out.elmi);
}

#[test]
fn produced_elmi_truncations_are_errors() {
    let Some(o) = oracle("shared") else { return };
    let out = o
        .run(&fixtures().join("m1-literals"), Variant::Pristine, &["src/Main.elm".into()])
        .expect("run");
    let bytes = out.elmi.get("Main.elmi").expect("Main.elmi").clone();
    nuni_parity::on_big_stack(|| {
        for cut in 0..bytes.len() {
            assert!(elmbin::read_elmi(&bytes[..cut]).is_err(), "truncation at {cut} decoded");
        }
        let mut state = 7u64;
        for _ in 0..500 {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let mut copy = bytes.clone();
            let at = (state >> 33) as usize % copy.len();
            copy[at] ^= ((state >> 13) as u8) | 1;
            let _ = elmbin::read_elmi(&copy);
        }
    });
}

#[test]
fn environment_failures_are_not_cached() {
    let Some(o) = oracle("failures") else { return };
    let _ = std::fs::remove_dir_all(&o.root);
    let before = entries(&o.root);
    let err = o
        .run(&fixtures().join("oracle-bad-elm-json"), Variant::Pristine, &["src/Main.elm".into()])
        .unwrap_err();
    assert!(matches!(err, OracleError::Failure(_)), "expected an oracle-failure, got {err}");
    assert_eq!(entries(&o.root), before, "a failure must not create a cache entry");
}

#[test]
fn interrupted_write_leaves_no_entry() {
    let Some(mut o) = oracle("interrupted") else { return };
    let _ = std::fs::remove_dir_all(&o.root);
    o.fail_before_publish = true;
    let err = o
        .run(&fixtures().join("m1-literals"), Variant::Pristine, &["src/Main.elm".into()])
        .unwrap_err();
    assert!(matches!(err, OracleError::Setup(_)));
    assert!(
        published(&o.root).is_empty(),
        "an interrupted write published {:?}",
        published(&o.root)
    );
    // The next, uninterrupted run is not confused by the leftover stage.
    o.fail_before_publish = false;
    let out = o
        .run(&fixtures().join("m1-literals"), Variant::Pristine, &["src/Main.elm".into()])
        .expect("run");
    assert!(!out.cached);
}

#[test]
fn concurrent_cold_runs_publish_one_binary_and_one_entry() {
    let Some(o) = oracle(&format!("cold-{}", std::process::id())) else { return };
    let _ = std::fs::remove_dir_all(&o.root);
    let dir = fixtures().join("m1-literals");
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                s.spawn(|| {
                    o.run(&dir, Variant::Pristine, &["src/Main.elm".into()]).map(|out| out.exit)
                })
            })
            .collect();
        for h in handles {
            assert_eq!(h.join().expect("no panic").expect("run"), 0);
        }
    });
    let bins: Vec<_> =
        std::fs::read_dir(o.root.join("bin")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(bins, ["elm-0.19.1"], "exactly one binary, no stage leftovers");
    let es = entries(&o.root);
    assert_eq!(published(&o.root).len(), 1, "exactly one entry: {es:?}");
    assert!(
        es.iter().all(|p| !p.file_name().unwrap().to_string_lossy().contains(".stage-")),
        "stage leftovers: {es:?}"
    );
    let _ = std::fs::remove_dir_all(&o.root);
}

/// Pins the oracle behaviour the verdict method relies on (milestone 1, checkpoint 4).
/// One invocation listing every module: a failed module is reported, an independent module
/// still compiles, and a module importing a failed one is neither reported nor compiled.
#[test]
fn verdict_method_b_on_blocked_and_cycle_fixtures() {
    use nuni_base::Phase;
    use nuni_parity::oracle::{OracleVerdict, module_verdicts};
    let Some(o) = oracle("shared") else { return };
    let dir = fixtures().join("verdict-method/blocked");
    let paths: Vec<String> = ["src/A.elm", "src/B.elm", "src/C.elm"].map(String::from).to_vec();
    let out = o.run(&dir, Variant::Pristine, &paths).expect("run");
    let v = module_verdicts(&out, &["A".into(), "B".into(), "C".into()]);
    assert!(matches!(v[0].1, OracleVerdict::Reject(Phase::Syntax, _)), "{v:?}");
    assert_eq!(v[1].1, OracleVerdict::Blocked, "{v:?}");
    assert_eq!(v[2].1, OracleVerdict::Accept, "{v:?}");

    let dir = fixtures().join("verdict-method/cycle");
    let paths: Vec<String> = ["src/X.elm", "src/Y.elm", "src/Z.elm"].map(String::from).to_vec();
    let out = o.run(&dir, Variant::Pristine, &paths).expect("run");
    let v = module_verdicts(&out, &["X".into(), "Y".into(), "Z".into()]);
    assert_eq!(v[0].1, OracleVerdict::ProjectError, "{v:?}");
    assert_eq!(v[1].1, OracleVerdict::ProjectError, "{v:?}");
    assert_eq!(v[2].1, OracleVerdict::Excluded("build-failed".into()), "{v:?}");
}

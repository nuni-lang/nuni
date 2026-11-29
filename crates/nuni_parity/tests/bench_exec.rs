//! `nuni_parity bench-exec` measures a child's peak memory (plan M6, Invariants: `bench`).

use std::process::Command;

#[test]
fn bench_exec_measures_a_childs_peak_memory() {
    // A child that touches a known 200 MiB; its RSS, plus the interpreter, must read
    // 200-230 MiB. Skipped visibly without python3.
    if Command::new("python3").arg("-c").arg("pass").status().is_err() {
        eprintln!("skipped: no python3");
        return;
    }
    let dir = std::env::temp_dir().join(format!("nuni-bench-exec-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out");
    let report = Command::new(env!("CARGO_BIN_EXE_nuni_parity"))
        .args(["bench-exec", "60"])
        .arg(&out)
        .args(["python3", "-c", "b = bytearray(200 * 1024 * 1024); print(len(b))"])
        .output()
        .unwrap();
    let line = String::from_utf8(report.stdout).unwrap();
    let fields: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(fields.len(), 3, "{line:?}");
    let mib = fields[1].parse::<u64>().unwrap() as f64 / 1024.0;
    assert!((200.0..=230.0).contains(&mib), "peak {mib} MiB");
    assert_eq!(fields[2], "0");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "209715200\n", "stdout goes to the file");
    // A command killed by the timeout reports a signal.
    let killed = Command::new(env!("CARGO_BIN_EXE_nuni_parity"))
        .args(["bench-exec", "1"])
        .arg(&out)
        .args(["sleep", "30"])
        .output()
        .unwrap();
    assert!(String::from_utf8(killed.stdout).unwrap().trim_end().ends_with(" signal"));
    let _ = std::fs::remove_dir_all(&dir);
}

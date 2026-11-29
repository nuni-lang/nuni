//! The speed and memory gate (architecture: Performance workloads & targets; plan M6):
//! `bench setup` and `bench` time nuni against every official release on the gate projects
//! of `parity/bench.toml`.
//!
//! Every tool checks the same code: a *work copy* of each project whose `elm.json` names the
//! corpus solution's exact versions. Each (tool, project) pair gets its own `ELM_HOME`
//! holding exactly that solution, so no resolver ever chooses a version. A release's home is
//! filled by one online `elm make` of a *fill copy* (an application whose direct
//! dependencies are the whole solution), because the newer releases read no home staged in
//! 0.19.1's layout (M6-D1); nuni's is staged by the corpus stager (M6-D2). Everything is
//! published whole, with a marker naming the corpus snapshot, and timing runs offline.
//!
//! Each timed run is spawned by a short-lived `bench-exec` helper ([`exec`]), so the helper's
//! children's peak RSS is that run's alone (M6-D3); a run is valid only if Elm exits 0, or
//! nuni exits 0 or 1 and prints exactly what setup recorded. Each `bench` run writes
//! `$NUNI_CACHE/bench/results/<unix seconds>-<commit, 12 hex>.json`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::manifest::Entry;
use super::stage::Home;
use super::{Corpus, fetch, module_paths};
use crate::oracle::{sha256_hex, stage_then_publish};

/// `parity/bench.toml`.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// Timed runs per command.
    pub runs: usize,
    /// Untimed runs before them.
    pub warmup: usize,
    /// The 1-minute load average a batch waits to fall below.
    pub max_load: f64,
    /// The releases besides 0.19.1 (whose pin is the oracle's).
    pub releases: Vec<Release>,
    /// The projects, in order.
    pub projects: Vec<Project>,
}

/// A pinned official release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// `0.19.2`.
    pub version: String,
    /// The release asset: a gzipped linux-x64 binary.
    pub asset: String,
    /// SHA-256 of the gunzipped binary.
    pub sha256: String,
}

impl Release {
    fn url(&self) -> String {
        format!("https://github.com/elm/compiler/releases/download/{}/{}", self.version, self.asset)
    }
}

/// A benchmarked project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// Its short name (directories are named after it).
    pub name: String,
    /// The corpus member it is, or `None` for one built by setup (`mega`).
    pub member: Option<String>,
    /// Whether it gates.
    pub gate: bool,
    /// For `mega`: the hash of the tree setup must build (`None` until the first setup).
    pub mega_hash: Option<String>,
}

/// Every key `bench.toml` may use, by where it appears.
const TOP_KEYS: &[&str] = &["runs", "warmup", "max_load", "releases", "projects"];
const RELEASE_KEYS: &[&str] = &["version", "asset", "sha256"];
const PROJECT_KEYS: &[&str] = &["name", "member", "gate", "mega_hash"];

/// The keys of a line, `key = …` at its start or after `{` or `,`.
fn keys(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut in_string = false;
    let mut start = 0;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_string = !in_string,
            '{' | ',' if !in_string => start = i + 1,
            '=' if !in_string => {
                let k = line[start..i].trim();
                if !k.is_empty() {
                    out.push(k);
                }
                start = line.len();
            }
            _ => {}
        }
    }
    out
}

/// The value of `name = …` in `line`: a quoted string or a bare word.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let at = line.find(&format!("{name} = "))? + name.len() + 3;
    let rest = &line[at..];
    match rest.strip_prefix('"') {
        Some(q) => q.split('"').next(),
        None => rest.split([',', ' ', '}']).next(),
    }
}

/// Parses `bench.toml`: top-level `runs`, `warmup`, `max_load`, then one `{ … }` per line
/// inside `releases = [ … ]` and `projects = [ … ]`. Unknown keys are errors.
pub fn parse_spec(text: &str) -> Result<Spec, String> {
    let mut spec =
        Spec { runs: 0, warmup: 0, max_load: 0.0, releases: Vec::new(), projects: Vec::new() };
    let mut section = "";
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split(" #").next().unwrap_or("").trim();
        let err = |what: String| format!("bench.toml:{}: {what}", n + 1);
        if line.is_empty() || line.starts_with('#') || line == "]" {
            continue;
        }
        if line.starts_with('{') {
            let allowed = match section {
                "releases" => RELEASE_KEYS,
                "projects" => PROJECT_KEYS,
                _ => return Err(err("an entry outside releases or projects".into())),
            };
            if let Some(k) = keys(line).into_iter().find(|k| !allowed.contains(k)) {
                return Err(err(format!("unknown key {k:?} in {section}")));
            }
            let need = |k: &str| field(line, k).ok_or_else(|| err(format!("{section} need {k}")));
            if section == "releases" {
                let sha256 = need("sha256")?.to_owned();
                if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(err(format!("sha256 {sha256:?} is not 64 hex digits")));
                }
                spec.releases.push(Release {
                    version: need("version")?.to_owned(),
                    asset: need("asset")?.to_owned(),
                    sha256: sha256.to_ascii_lowercase(),
                });
            } else {
                spec.projects.push(Project {
                    name: need("name")?.to_owned(),
                    member: field(line, "member").map(str::to_owned),
                    mega_hash: field(line, "mega_hash").map(str::to_owned),
                    gate: match need("gate")? {
                        "true" => true,
                        "false" => false,
                        g => return Err(err(format!("gate must be true or false, not {g:?}"))),
                    },
                });
            }
            continue;
        }
        let ks = keys(line);
        let Some(&k) = ks.first() else { return Err(err(format!("cannot read {line:?}"))) };
        if !TOP_KEYS.contains(&k) {
            return Err(err(format!("unknown key {k:?}")));
        }
        let value = || field(line, k).ok_or_else(|| err(format!("{k} needs a value")));
        match k {
            "releases" | "projects" => section = k,
            "runs" => spec.runs = value()?.parse().map_err(|_| err("runs is a number".into()))?,
            "warmup" => {
                spec.warmup = value()?.parse().map_err(|_| err("warmup is a number".into()))?;
            }
            _ => {
                spec.max_load = value()?.parse().map_err(|_| err("max_load is a number".into()))?
            }
        }
    }
    if spec.runs == 0 || spec.max_load <= 0.0 {
        return Err("bench.toml: runs and max_load must be set and positive".into());
    }
    Ok(spec)
}

/// One measured run, as `bench-exec` reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// Wall time.
    pub wall: Duration,
    /// Peak resident set of the measured process, KiB.
    pub max_rss_kib: u64,
    /// Its exit code, or `None` when a signal ended it.
    pub code: Option<i32>,
}

/// The summary of one command's timed runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// Median wall time, ms.
    pub median_ms: f64,
    /// Sample standard deviation over the median, percent.
    pub spread: f64,
    /// The largest peak RSS, KiB.
    pub max_rss_kib: u64,
}

impl Stats {
    /// Summarizes `runs` (at least one).
    pub fn of(runs: &[Run]) -> Stats {
        let mut ms: Vec<f64> = runs.iter().map(|r| r.wall.as_secs_f64() * 1000.0).collect();
        ms.sort_by(f64::total_cmp);
        let median = if ms.len() % 2 == 1 {
            ms[ms.len() / 2]
        } else {
            (ms[ms.len() / 2 - 1] + ms[ms.len() / 2]) / 2.0
        };
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        let var = if ms.len() > 1 {
            ms.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (ms.len() - 1) as f64
        } else {
            0.0
        };
        Stats {
            median_ms: median,
            spread: 100.0 * var.sqrt() / median,
            max_rss_kib: runs.iter().map(|r| r.max_rss_kib).max().unwrap_or(0),
        }
    }
}

/// A project's verdict: nuni at default threads against the fastest release at its default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Judgement {
    /// The fastest release's median over nuni's.
    pub ratio: f64,
    /// Whether nuni's peak RSS is below that release's.
    pub less_memory: bool,
    /// At least 10x and less memory.
    pub pass: bool,
}

/// The gate's rule (architecture: Performance workloads & targets).
pub fn judge(releases: &[Stats], nuni: Stats) -> Judgement {
    let fastest = releases
        .iter()
        .min_by(|a, b| a.median_ms.total_cmp(&b.median_ms))
        .expect("at least one release");
    let ratio = fastest.median_ms / nuni.median_ms;
    let less_memory = nuni.max_rss_kib < fastest.max_rss_kib;
    Judgement { ratio, less_memory, pass: ratio >= 10.0 && less_memory }
}

/// The exit code of a `bench` run: 1 when a gate project fails, else 3 when a batch was
/// measured under load, else 0. Errors exit 2 before this is reached.
pub fn exit_code(gates: &[Judgement], under_load: bool) -> u8 {
    if gates.iter().any(|j| !j.pass) {
        1
    } else if under_load {
        3
    } else {
        0
    }
}

/// What setup recorded about a project: what every timed nuni run must print.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    /// SHA-256 of nuni's stdout.
    pub stdout_sha256: String,
    /// The modules it accepted (`Name: ok` lines).
    pub accepted: usize,
}

impl Record {
    /// The record of one nuni stdout.
    pub fn of(stdout: &[u8]) -> Record {
        let accepted = stdout.split(|&b| b == b'\n').filter(|l| l.ends_with(b": ok")).count();
        Record { stdout_sha256: sha256_hex(stdout), accepted }
    }
}

/// Whether a run counts: Elm exited 0; nuni exited 0 or 1 (1: the project has errors, which
/// the record pins) and printed what setup recorded. A signal, an input error (2) or a panic
/// (101) is an error, never a timing.
pub fn validate(what: &str, run: &Run, nuni: Option<(&Record, &[u8])>) -> Result<(), String> {
    let ok = match nuni {
        Some(_) => matches!(run.code, Some(0 | 1)),
        None => run.code == Some(0),
    };
    if !ok {
        return Err(format!("{what}: exited with {:?} (a signal when None)", run.code));
    }
    if let Some((record, stdout)) = nuni {
        let got = Record::of(stdout);
        if &got != record {
            return Err(format!(
                "{what}: printed something else than setup recorded ({} accepted, expected {})",
                got.accepted, record.accepted
            ));
        }
    }
    Ok(())
}

/// The marker a published directory carries last: the snapshot it was built from.
const MARKER: &str = ".bench-complete";

/// Inside `mega`: its solution, drops and lines (a dot file, outside its hash).
const MEGA_RECORD: &str = ".mega.json";

/// Whether `dir` is published for `snapshot`.
pub fn is_complete(dir: &Path, snapshot: &str) -> bool {
    std::fs::read_to_string(dir.join(MARKER)).is_ok_and(|s| s == snapshot)
}

fn mark(dir: &Path, snapshot: &str) -> Result<(), String> {
    std::fs::write(dir.join(MARKER), snapshot).map_err(|e| format!("{}: {e}", dir.display()))
}

/// Builds `dest` with `fill` unless it is complete for `snapshot`. A directory there that is
/// not is refused, never deleted: the cache is the owner's to clear.
fn publish_once(
    dest: &Path,
    snapshot: &str,
    fill: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    if is_complete(dest, snapshot) {
        return Ok(());
    }
    if dest.exists() {
        return Err(format!(
            "{} is incomplete or from another corpus snapshot; remove it and rerun `bench setup`",
            dest.display()
        ));
    }
    stage_then_publish(dest, |stage| {
        std::fs::create_dir_all(stage).map_err(|e| format!("{}: {e}", stage.display()))?;
        fill(stage)?;
        mark(stage, snapshot)
    })
}

/// An exact version range for a package `elm.json`: `x.y.z <= v < x.y.(z+1)`.
fn exact_range(v: &str) -> String {
    let mut parts: Vec<u64> = v.split('.').filter_map(|p| p.parse().ok()).collect();
    let low = v.to_owned();
    if let Some(last) = parts.last_mut() {
        *last += 1;
    }
    let high: Vec<String> = parts.iter().map(u64::to_string).collect();
    format!("{low} <= v < {}", high.join("."))
}

/// `elm_json` for elm `version`: a package's dependencies narrowed to their solution
/// versions (one missing from the solution, a test dependency never solved, is dropped); an
/// application's are already exact, and its `elm-version` becomes `version`, which a newer
/// release requires of an application.
fn narrowed(
    elm_json: &serde_json::Value,
    solution: &[(String, String)],
    version: &str,
) -> serde_json::Value {
    let mut out = elm_json.clone();
    if out["type"] != "package" {
        out["elm-version"] = serde_json::Value::String(version.to_owned());
        return out;
    }
    for key in ["dependencies", "test-dependencies"] {
        if let Some(deps) = out.get_mut(key).and_then(|d| d.as_object_mut()) {
            let names: Vec<String> = deps.keys().cloned().collect();
            for n in names {
                match solution.iter().find(|(p, _)| *p == n) {
                    Some((_, v)) => {
                        deps.insert(n, serde_json::Value::String(exact_range(v)));
                    }
                    None => {
                        deps.remove(&n);
                    }
                }
            }
        }
    }
    out
}

/// The fill copy's `elm.json` for elm `version`: an application whose direct dependencies
/// are the solution.
fn fill_elm_json(solution: &[(String, String)], version: &str) -> String {
    let direct: serde_json::Map<String, serde_json::Value> =
        solution.iter().map(|(p, v)| (p.clone(), serde_json::Value::String(v.clone()))).collect();
    serde_json::json!({
        "type": "application",
        "source-directories": ["src"],
        "elm-version": version,
        "dependencies": { "direct": direct, "indirect": {} },
        "test-dependencies": { "direct": {}, "indirect": {} },
    })
    .to_string()
}

/// The hash of a project's modules, by path then content (`elm.json` aside, which work copies
/// rewrite).
fn modules_hash(dir: &Path) -> Result<String, String> {
    let mut all = Vec::new();
    for f in module_paths(dir)? {
        let bytes = std::fs::read(dir.join(&f)).map_err(|e| format!("{f}: {e}"))?;
        all.extend_from_slice(f.as_bytes());
        all.push(0);
        all.extend_from_slice(sha256_hex(&bytes).as_bytes());
        all.push(b'\n');
    }
    Ok(sha256_hex(&all))
}

/// The `(package, version)` directories installed in a release's home.
fn installed(home: &Path, version: &str) -> Result<Vec<(String, String)>, String> {
    let root = home.join(version).join("packages");
    let read = |d: &Path| -> Result<Vec<String>, String> {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .map_err(|e| format!("{}: {e}", d.display()))?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        Ok(v)
    };
    let mut out = Vec::new();
    for author in read(&root)? {
        for project in read(&root.join(&author))? {
            for v in read(&root.join(&author).join(&project))? {
                out.push((format!("{author}/{project}"), v));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// A tool that is timed: a release, or nuni.
#[derive(Clone, Debug)]
struct Tool {
    /// `elm 0.19.2` or `nuni`.
    name: String,
    /// `0.19.2`, or nuni's `--version` line.
    version: String,
    binary: PathBuf,
}

/// The 1-minute load average.
fn load() -> f64 {
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|x| x.parse().ok()))
        .unwrap_or(0.0)
}

/// Waits up to 30 minutes for the load to fall below `max`; whether it did, and the load.
fn wait_for_quiet(max: f64) -> (bool, f64) {
    let until = std::time::Instant::now() + Duration::from_secs(30 * 60);
    loop {
        let l = load();
        if l < max {
            return (true, l);
        }
        if std::time::Instant::now() > until {
            return (false, l);
        }
        std::thread::sleep(Duration::from_secs(15));
    }
}

/// One command's batch in a `bench` run.
#[derive(Clone, Debug, serde::Serialize)]
struct Row {
    project: String,
    tool: String,
    version: String,
    threads: String,
    median_ms: f64,
    spread: f64,
    max_rss_kib: u64,
    load: f64,
    under_load: bool,
}

impl Corpus {
    fn bench_dir(&self) -> PathBuf {
        self.oracle.root.join("bench")
    }

    /// The pinned releases, 0.19.1 first, fetched and verified.
    fn releases(&self, spec: &Spec) -> Result<Vec<Tool>, String> {
        let mut out = vec![Tool {
            name: "elm 0.19.1".into(),
            version: "0.19.1".into(),
            binary: self.oracle.ensure_binary().map_err(|e| e.to_string())?,
        }];
        for r in &spec.releases {
            let binary = self
                .oracle
                .fetch_release(&r.version, &r.url(), &r.sha256)
                .map_err(|e| e.to_string())?;
            out.push(Tool {
                name: format!("elm {}", r.version),
                version: r.version.clone(),
                binary,
            });
        }
        Ok(out)
    }

    /// The manifest entry of a corpus member.
    fn bench_entry(&self, m: &super::manifest::Manifest, key: &str) -> Result<Entry, String> {
        m.packages
            .get(key)
            .or_else(|| m.projects.get(key))
            .filter(|e| e.included())
            .cloned()
            .ok_or_else(|| format!("{key}: not an included corpus member"))
    }

    /// `bench setup`: the releases, and per project the work copy, every home, and nuni's
    /// record. Each step is skipped when already published for this snapshot.
    pub fn bench_setup(&self, spec: &Spec, nuni: &Path) -> Result<String, String> {
        let m = self.load()?;
        let snapshot = m.snapshot_sha256.clone();
        let meta = self.meta();
        let registry_dat = self.registry_dat(&m)?;
        let releases = self.releases(spec)?;
        let nuni = nuni_tool(nuni)?;
        let bench = self.bench_dir();
        let mut out = String::new();
        for p in &spec.projects {
            let (key, src, deps) = match &p.member {
                Some(key) => {
                    let e = self.bench_entry(&m, key)?;
                    (key.clone(), self.member_dir(key, &e), e.deps)
                }
                None => {
                    let (dir, deps, note) = self.mega(p, &snapshot)?;
                    out.push_str(&note);
                    ("mega".to_owned(), dir, deps)
                }
            };
            let key = &key;
            let solution: Vec<(String, String)> = deps
                .iter()
                .map(|d| {
                    let (n, v) = d.rsplit_once('@').expect("manifest keys parse");
                    (n.to_owned(), v.to_owned())
                })
                .collect();
            // One work copy per release: they differ at most in an application's
            // `elm-version`. nuni checks 0.19.1's.
            for r in &releases {
                publish_once(&self.work_dir(&r.version, p), &snapshot, |stage| {
                    let json: serde_json::Value = serde_json::from_slice(
                        &std::fs::read(src.join("elm.json")).map_err(|e| format!("{key}: {e}"))?,
                    )
                    .map_err(|e| format!("{key}: elm.json: {e}"))?;
                    for f in module_paths(&src)? {
                        let to = stage.join(&f);
                        std::fs::create_dir_all(to.parent().expect("a parent"))
                            .map_err(|e| format!("{}: {e}", to.display()))?;
                        std::fs::copy(src.join(&f), &to).map_err(|e| format!("{f}: {e}"))?;
                    }
                    fetch::write_atomic(
                        &stage.join("elm.json"),
                        serde_json::to_string_pretty(&narrowed(&json, &solution, &r.version))
                            .expect("JSON")
                            .as_bytes(),
                    )
                })?;
            }
            let work = self.work_dir("0.19.1", p);
            let mut want = solution.clone();
            want.sort();
            for r in &releases {
                let home = bench.join(format!("home-{}-{}", r.version, p.name));
                publish_once(&home, &snapshot, |stage| {
                    let fill = stage.join("fill");
                    std::fs::create_dir_all(fill.join("src")).map_err(|e| e.to_string())?;
                    std::fs::write(fill.join("elm.json"), fill_elm_json(&solution, &r.version))
                        .map_err(|e| e.to_string())?;
                    std::fs::write(
                        fill.join("src/Fill.elm"),
                        "module Fill exposing (x)\n\n\nx =\n    1\n",
                    )
                    .map_err(|e| e.to_string())?;
                    // Online, once: Elm downloads the solution and builds its artifacts.
                    let s = std::process::Command::new(&r.binary)
                        .args(["make", "src/Fill.elm", "--output=/dev/null"])
                        .current_dir(&fill)
                        .env("ELM_HOME", stage)
                        .stdin(std::process::Stdio::null())
                        .output()
                        .map_err(|e| format!("{}: {e}", r.name))?;
                    if !s.status.success() {
                        return Err(format!(
                            "{} could not fill its home for {} (it needs the network once):\n{}",
                            r.name,
                            p.name,
                            String::from_utf8_lossy(&s.stderr)
                        ));
                    }
                    std::fs::remove_dir_all(&fill).map_err(|e| e.to_string())?;
                    let got = installed(stage, &r.version)?;
                    if got != want {
                        return Err(format!(
                            "{} installed {got:?} for {}, not its solution {want:?}",
                            r.name, p.name
                        ));
                    }
                    Ok(())
                })?;
            }
            let home = bench.join(format!("home-nuni-{}", p.name));
            publish_once(&home, &snapshot, |stage| {
                Home::create_in(
                    stage.to_path_buf(),
                    &self.cache,
                    &self.cache.join("artifacts"),
                    &registry_dat,
                    self.staged(&meta, &deps)?,
                )?
                .keep();
                Ok(())
            })?;
            if p.member.is_none() {
                self.check_mega_copies(&releases, p)?;
            }
            // Every release builds the work copy offline once, and nuni's output is recorded.
            let modules = module_paths(&work)?;
            for r in &releases {
                let dir = self.work_dir(&r.version, p);
                let run =
                    self.measure(&elm_command(r, &modules), &dir, &self.release_home(r, p))?;
                validate(&format!("{} on {}", r.name, p.name), &run, None).map_err(|e| {
                    format!("{e}{}", exec::stderr_tail(&self.bench_dir().join("out/discard")))
                })?;
            }
            let stdout = bench.join("out").join(format!("{}.stdout", p.name));
            let run = exec::run_measured(&nuni_command(&nuni, &work, None), &work, &home, &stdout)?;
            let printed = std::fs::read(&stdout).map_err(|e| e.to_string())?;
            let record = Record::of(&printed);
            // The record must describe a real check: what nuni printed is taken on trust.
            validate(&format!("nuni on {}", p.name), &run, Some((&record, &printed)))
                .map_err(|e| format!("{e}{}", exec::stderr_tail(&stdout)))?;
            if record.accepted == 0 {
                return Err(format!(
                    "nuni on {}: accepted no module{}",
                    p.name,
                    exec::stderr_tail(&stdout)
                ));
            }
            fetch::write_atomic(
                &bench.join(format!("record-{}.json", p.name)),
                serde_json::to_string(&record).expect("JSON").as_bytes(),
            )?;
            out.push_str(&format!(
                "{}: work copy, {} homes and nuni's record ({} accepted) ready\n",
                p.name,
                releases.len() + 1,
                record.accepted
            ));
        }
        Ok(out)
    }

    /// The work copy elm `version` builds (nuni checks 0.19.1's).
    fn work_dir(&self, version: &str, p: &Project) -> PathBuf {
        self.bench_dir().join("work").join(version).join(&p.name)
    }

    /// `mega`, built once per snapshot into `bench/mega`: its directory, its solution and a
    /// line for the report. Its tree must hash to `bench.toml`'s `mega_hash`; without one,
    /// the report gives the hash to commit.
    fn mega(&self, p: &Project, snapshot: &str) -> Result<(PathBuf, Vec<String>, String), String> {
        let dir = self.bench_dir().join("mega");
        publish_once(&dir, snapshot, |stage| {
            let built = self.build_mega(stage)?;
            fetch::write_atomic(
                &stage.join(MEGA_RECORD),
                serde_json::to_string_pretty(&serde_json::json!({
                    "deps": built.deps, "dropped": built.dropped, "lines": built.lines,
                }))
                .expect("JSON")
                .as_bytes(),
            )
        })?;
        let record: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join(MEGA_RECORD)).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let deps: Vec<String> = record["deps"]
            .as_array()
            .map(|a| a.iter().filter_map(|d| d.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        let hash = super::mega::tree_hash(&dir)?;
        let note = match &p.mega_hash {
            Some(h) if *h == hash => {
                format!("mega: {} lines, hash matches bench.toml\n", record["lines"])
            }
            Some(h) => {
                return Err(format!(
                    "mega hashes to {hash}, not bench.toml's {h}: the corpus or the selection changed"
                ));
            }
            None => format!(
                "mega: {} lines, {} packages dropped; commit mega_hash = \"{hash}\" in bench.toml\n",
                record["lines"],
                record["dropped"].as_array().map_or(0, Vec::len)
            ),
        };
        Ok((dir, deps, note))
    }

    /// What was built from `mega` is of the `mega` there now: a work copy or home kept from
    /// an earlier `mega` of the same snapshot (its markers name only the snapshot) is refused.
    fn check_mega_copies(&self, releases: &[Tool], p: &Project) -> Result<(), String> {
        let mega = self.bench_dir().join("mega");
        let want = modules_hash(&mega)?;
        let record: serde_json::Value = serde_json::from_slice(
            &std::fs::read(mega.join(MEGA_RECORD)).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let mut deps: Vec<(String, String)> = record["deps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| d.as_str()?.rsplit_once('@').map(|(n, v)| (n.to_owned(), v.to_owned())))
            .collect();
        deps.sort();
        let stale = |what: &Path| {
            format!(
                "{} was built from another mega; remove it and rerun `bench setup`",
                what.display()
            )
        };
        for r in releases {
            let work = self.work_dir(&r.version, p);
            if modules_hash(&work)? != want {
                return Err(stale(&work));
            }
            let home = self.release_home(r, p);
            if installed(&home, &r.version)? != deps {
                return Err(stale(&home));
            }
        }
        Ok(())
    }

    fn release_home(&self, r: &Tool, p: &Project) -> PathBuf {
        self.bench_dir().join(format!("home-{}-{}", r.version, p.name))
    }

    /// One run through `bench-exec`, its output discarded.
    fn measure(&self, cmd: &[String], dir: &Path, home: &Path) -> Result<Run, String> {
        let out = self.bench_dir().join("out").join("discard");
        exec::run_measured(cmd, dir, home, &out)
    }

    /// `bench [--project NAME]`: per project, every release and nuni, validated, summarized
    /// and judged; one results file per run. Returns the report and the exit code.
    pub fn bench(
        &self,
        spec: &Spec,
        nuni: &Path,
        only: Option<&str>,
    ) -> Result<(String, u8), String> {
        let m = self.load()?;
        let snapshot = m.snapshot_sha256.clone();
        let releases = self.releases(spec)?;
        let nuni = nuni_tool(nuni)?;
        let bench = self.bench_dir();
        let mut report = String::new();
        let mut rows: Vec<Row> = Vec::new();
        let mut gates = Vec::new();
        let mut any_under_load = false;
        // Before measuring: a results file must name its commit.
        let commit = std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&self.repo)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default();
        let cpu = std::fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("model name"))
                    .and_then(|l| l.split(':').nth(1))
                    .map(|m| m.trim().to_owned())
            })
            .unwrap_or_default();
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if commit.is_empty() {
            return Err("bench: `git rev-parse HEAD` failed; run it from the repository".into());
        }
        for p in select(spec, only)? {
            let work = self.work_dir("0.19.1", p);
            let nuni_home = bench.join(format!("home-nuni-{}", p.name));
            let record_path = bench.join(format!("record-{}.json", p.name));
            let ready = is_complete(&nuni_home, &snapshot)
                && releases.iter().all(|r| {
                    is_complete(&self.release_home(r, p), &snapshot)
                        && is_complete(&self.work_dir(&r.version, p), &snapshot)
                });
            if !ready || !record_path.exists() {
                return Err(format!("{}: run `bench setup` first", p.name));
            }
            if p.member.is_none() {
                let hash = super::mega::tree_hash(&bench.join("mega"))?;
                if p.mega_hash.as_deref() != Some(hash.as_str()) {
                    return Err(format!(
                        "mega hashes to {hash}, not bench.toml's {:?}: commit it, or rerun setup",
                        p.mega_hash
                    ));
                }
                self.check_mega_copies(&releases, p)?;
            }
            let record: Record =
                serde_json::from_slice(&std::fs::read(&record_path).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            let modules = module_paths(&work)?;
            let mut batch = |tool: &Tool,
                             threads: &str,
                             cmd: Vec<String>,
                             (dir, home): (&Path, &Path),
                             nuni_record: Option<&Record>|
             -> Result<Stats, String> {
                let (quiet, l) = wait_for_quiet(spec.max_load);
                any_under_load |= !quiet;
                let stdout = bench.join("out").join(format!("{}.stdout", p.name));
                let mut runs = Vec::new();
                for i in 0..spec.warmup + spec.runs {
                    if nuni_record.is_none() {
                        let _ = std::fs::remove_dir_all(dir.join("elm-stuff"));
                    }
                    let run = exec::run_measured(&cmd, dir, home, &stdout)?;
                    let printed = std::fs::read(&stdout).map_err(|e| e.to_string())?;
                    let what = format!("{} ({threads}) on {}", tool.name, p.name);
                    validate(&what, &run, nuni_record.map(|r| (r, &printed[..])))
                        .map_err(|e| format!("{e}{}", exec::stderr_tail(&stdout)))?;
                    if i >= spec.warmup {
                        runs.push(run);
                    }
                }
                let s = Stats::of(&runs);
                rows.push(Row {
                    project: p.name.clone(),
                    tool: tool.name.clone(),
                    version: tool.version.clone(),
                    threads: threads.into(),
                    median_ms: s.median_ms,
                    spread: s.spread,
                    max_rss_kib: s.max_rss_kib,
                    load: l,
                    under_load: !quiet,
                });
                report.push_str(&format!(
                    "{:16} {:12} {:8} {:9.1} ms ±{:4.1}%  peak {:8.1} MiB  load {l:.1}{}\n",
                    p.name,
                    tool.name,
                    threads,
                    s.median_ms,
                    s.spread,
                    s.max_rss_kib as f64 / 1024.0,
                    if quiet { "" } else { "  UNDER LOAD" }
                ));
                Ok(s)
            };
            let mut release_stats = Vec::new();
            for r in &releases {
                let (home, dir) = (self.release_home(r, p), self.work_dir(&r.version, p));
                let at = (dir.as_path(), home.as_path());
                release_stats.push(batch(r, "default", elm_command(r, &modules), at, None)?);
                let mut one = elm_command(r, &modules);
                one.extend(["+RTS".into(), "-N1".into(), "-RTS".into()]);
                batch(r, "1", one, at, None)?;
            }
            let n = batch(
                &nuni,
                "default",
                nuni_command(&nuni, &work, None),
                (&work, &nuni_home),
                Some(&record),
            )?;
            let at = (work.as_path(), nuni_home.as_path());
            batch(&nuni, "1", nuni_command(&nuni, &work, Some(1)), at, Some(&record))?;
            let j = judge(&release_stats, n);
            report.push_str(&format!(
                "{}: {:.1}x the fastest release, {} memory: {}\n",
                p.name,
                j.ratio,
                if j.less_memory { "less" } else { "MORE" },
                if !p.gate {
                    "reported, not gated"
                } else if j.pass {
                    "pass"
                } else {
                    "FAIL"
                }
            ));
            if p.gate {
                gates.push(j);
            }
        }
        let code = exit_code(&gates, any_under_load);
        let short = &commit[..commit.len().min(12)];
        fetch::write_atomic(
            &bench.join("results").join(format!("{stamp}-{short}.json")),
            serde_json::to_string_pretty(&serde_json::json!({
                "commit": commit,
                "machine": { "cpu": cpu, "cores": cores },
                "unix_time": stamp,
                "exit": code,
                "rows": rows,
            }))
            .expect("JSON")
            .as_bytes(),
        )?;
        Ok((report, code))
    }
}

/// The projects `bench` runs: all, or the one named (a name not in `bench.toml` is an error,
/// so a typo never measures nothing and passes).
pub fn select<'a>(spec: &'a Spec, only: Option<&str>) -> Result<Vec<&'a Project>, String> {
    match only {
        None => Ok(spec.projects.iter().collect()),
        Some(o) => match spec.projects.iter().find(|p| p.name == o) {
            Some(p) => Ok(vec![p]),
            None => {
                let names: Vec<&str> = spec.projects.iter().map(|p| p.name.as_str()).collect();
                Err(format!("bench: no project {o:?}; bench.toml has {}", names.join(", ")))
            }
        },
    }
}

/// The nuni binary, refused unless it is a release build.
fn nuni_tool(path: &Path) -> Result<Tool, String> {
    // Absolute: timed runs start in the work copy.
    let path = &path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
    let out = std::process::Command::new(path)
        .arg("--version")
        .output()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let version = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if !version.ends_with("(release)") {
        return Err(format!("{}: not a release build ({version:?})", path.display()));
    }
    Ok(Tool { name: "nuni".into(), version, binary: path.to_path_buf() })
}

fn elm_command(r: &Tool, modules: &[String]) -> Vec<String> {
    let mut cmd =
        vec!["unshare".into(), "-rn".into(), r.binary.display().to_string(), "make".into()];
    cmd.extend(modules.iter().cloned());
    cmd.push("--output=/dev/null".into());
    cmd
}

fn nuni_command(nuni: &Tool, work: &Path, jobs: Option<usize>) -> Vec<String> {
    let mut cmd =
        vec![nuni.binary.display().to_string(), "check".into(), work.display().to_string()];
    if let Some(j) = jobs {
        cmd.extend(["--jobs".into(), j.to_string()]);
    }
    cmd
}

/// The `bench-exec` helper: runs one command and reports its wall time and peak RSS.
pub mod exec {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::Run;

    /// How long one measured run may take.
    pub const TIMEOUT: Duration = Duration::from_secs(600);

    /// Runs `cmd` in `dir` with `ELM_HOME=home` through a fresh `bench-exec` helper, its
    /// stdout to `stdout` (a pipe would fill and block the wait).
    pub fn run_measured(
        cmd: &[String],
        dir: &Path,
        home: &Path,
        stdout: &Path,
    ) -> Result<Run, String> {
        if let Some(d) = stdout.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let out = std::process::Command::new(me)
            .arg("bench-exec")
            .arg(TIMEOUT.as_secs().to_string())
            .arg(stdout)
            .args(cmd)
            .current_dir(dir)
            .env("ELM_HOME", home)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("bench-exec: {e}"))?;
        parse_report(&String::from_utf8_lossy(&out.stdout))
            .ok_or_else(|| format!("bench-exec failed: {}", String::from_utf8_lossy(&out.stderr)))
    }

    /// Where a run's stderr goes: beside its stdout.
    fn stderr_path(stdout: &Path) -> std::path::PathBuf {
        stdout.with_extension("stderr")
    }

    /// The last lines of the stderr of the run whose stdout is `stdout`, for an error message.
    pub fn stderr_tail(stdout: &Path) -> String {
        let text = std::fs::read_to_string(stderr_path(stdout)).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        let tail = lines[lines.len().saturating_sub(12)..].join("\n");
        if tail.is_empty() { String::new() } else { format!("; its stderr ends:\n{tail}") }
    }

    /// `wall_ns max_rss_kib code` (`code` is `signal` when a signal ended the child).
    fn parse_report(s: &str) -> Option<Run> {
        let mut it = s.split_whitespace();
        let wall = Duration::from_nanos(it.next()?.parse().ok()?);
        let max_rss_kib = it.next()?.parse().ok()?;
        let code = match it.next()? {
            "signal" => None,
            c => Some(c.parse().ok()?),
        };
        Some(Run { wall, max_rss_kib, code })
    }

    /// The helper's body (`nuni_parity bench-exec TIMEOUT_SECS STDOUT CMD…`): runs CMD, kills
    /// it after the timeout, and prints the report line. Its own children are only CMD, so
    /// their peak RSS is CMD's.
    pub fn main(timeout_secs: &str, stdout: &str, cmd: &[&str]) -> Result<u8, String> {
        use std::os::unix::process::ExitStatusExt;
        let timeout = Duration::from_secs(timeout_secs.parse().map_err(|_| "timeout in seconds")?);
        let (prog, args) = cmd.split_first().ok_or("bench-exec: no command")?;
        let file = std::fs::File::create(stdout).map_err(|e| format!("{stdout}: {e}"))?;
        let start = Instant::now();
        let mut child = std::process::Command::new(prog)
            .args(args)
            .stdout(file)
            .stderr(
                std::fs::File::create(stderr_path(Path::new(stdout))).map_err(|e| e.to_string())?,
            )
            .stdin(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("{prog}: {e}"))?;
        let pid = nix::unistd::Pid::from_raw(child.id() as i32);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        let watchdog = std::thread::spawn(move || {
            if wait.recv_timeout(timeout).is_err() {
                let _ = nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL);
            }
        });
        let status = child.wait().map_err(|e| e.to_string())?;
        let wall = start.elapsed();
        let _ = done.send(());
        let _ = watchdog.join();
        let usage = nix::sys::resource::getrusage(nix::sys::resource::UsageWho::RUSAGE_CHILDREN)
            .map_err(|e| e.to_string())?;
        let code = match (status.code(), status.signal()) {
            (Some(c), _) => c.to_string(),
            _ => "signal".into(),
        };
        // Linux reports `ru_maxrss` in KiB.
        println!("{} {} {code}", wall.as_nanos(), usage.max_rss());
        Ok(0)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn reports_parse() {
            let r = parse_report("1500000 2048 0\n").unwrap();
            assert_eq!(
                (r.wall, r.max_rss_kib, r.code),
                (Duration::from_micros(1500), 2048, Some(0))
            );
            assert_eq!(parse_report("1 2 signal").unwrap().code, None);
            assert!(parse_report("garbage").is_none());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = r#"runs = 10
warmup = 2
max_load = 4.0
releases = [    # a comment
  { version = "0.19.2", asset = "elm-0.19.2-linux-x64.gz", sha256 = "c4db5a7ef59fc582a1df29c16383520015e9cefb0802e6eb49955e49211d7948" },
]
projects = [
  { name = "noredink-ui", member = "NoRedInk/noredink-ui@35.9.3", gate = true },
  { name = "mega", gate = true, mega_hash = "x" },
]
"#;

    #[test]
    fn the_spec_parses() {
        let s = parse_spec(SPEC).unwrap();
        assert_eq!((s.runs, s.warmup, s.max_load), (10, 2, 4.0));
        assert_eq!(s.releases[0].version, "0.19.2");
        assert_eq!(
            s.releases[0].url(),
            "https://github.com/elm/compiler/releases/download/0.19.2/elm-0.19.2-linux-x64.gz"
        );
        assert_eq!(s.projects[0].member.as_deref(), Some("NoRedInk/noredink-ui@35.9.3"));
        assert_eq!((s.projects[1].member.as_deref(), s.projects[1].gate), (None, true));
    }

    #[test]
    fn the_committed_spec_parses() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/bench.toml");
        let s = parse_spec(&std::fs::read_to_string(path).unwrap()).unwrap();
        let versions: Vec<&str> = s.releases.iter().map(|r| r.version.as_str()).collect();
        assert_eq!(versions, ["0.19.2", "0.19.3"]);
        assert!(s.projects.iter().any(|p| p.name == "noredink-ui" && p.gate));
    }

    #[test]
    fn a_bad_hash_or_an_unknown_key_is_refused() {
        let short = SPEC.replace("c4db5a7ef59fc582", "c4db");
        assert!(parse_spec(&short).unwrap_err().contains("64 hex digits"));
        let nonhex = SPEC.replace("c4db5a7e", "c4dbzzzz");
        assert!(parse_spec(&nonhex).unwrap_err().contains("64 hex digits"));
        let key = SPEC.replace("gate = true }", "gate = true, fast = 1 }");
        assert!(parse_spec(&key).unwrap_err().contains("unknown key \"fast\""));
        let top = format!("{SPEC}timeout = 3\n");
        assert!(parse_spec(&top).unwrap_err().contains("unknown key \"timeout\""));
        let release = SPEC.replace("asset =", "url = \"x\", asset =");
        assert!(parse_spec(&release).unwrap_err().contains("unknown key \"url\""));
    }

    #[test]
    fn an_unknown_project_is_refused() {
        // regress: M6-CP1-R1-B2 (`--project noredink` measured nothing and exited 0)
        let s = parse_spec(SPEC).unwrap();
        assert_eq!(select(&s, None).unwrap().len(), 2);
        assert_eq!(select(&s, Some("mega")).unwrap()[0].name, "mega");
        let e = select(&s, Some("noredink")).unwrap_err();
        assert!(e.contains("no project \"noredink\"") && e.contains("noredink-ui, mega"), "{e}");
    }

    fn stats(ms: f64, mib: u64) -> Stats {
        Stats { median_ms: ms, spread: 1.0, max_rss_kib: mib * 1024 }
    }

    #[test]
    fn the_gate_takes_the_fastest_release() {
        // Hand-computed: 282 / 28 = 10.07 passes; 282 / 29 = 9.72 fails.
        let releases = [stats(320.0, 1571), stats(282.0, 1293), stats(284.0, 1382)];
        let pass = judge(&releases, stats(28.0, 62));
        assert!(pass.pass && pass.less_memory && (pass.ratio - 10.07).abs() < 0.01);
        assert!(!judge(&releases, stats(29.0, 62)).pass);
        // Memory is judged against the fastest release (1,293 MiB), not the largest.
        let heavy = judge(&releases, stats(20.0, 1300));
        assert!(!heavy.pass && !heavy.less_memory);
        assert_eq!(exit_code(&[pass], false), 0);
        assert_eq!(exit_code(&[pass], true), 3);
        assert_eq!(exit_code(&[pass, heavy], true), 1);
    }

    #[test]
    fn stats_are_median_spread_and_peak() {
        let run = |ms: u64, kib: u64| Run {
            wall: Duration::from_millis(ms),
            max_rss_kib: kib,
            code: Some(0),
        };
        let s = Stats::of(&[run(30, 10), run(10, 30), run(20, 20)]);
        // Median 20; sample stdev 10, so 50%.
        assert_eq!((s.median_ms, s.max_rss_kib), (20.0, 30));
        assert!((s.spread - 50.0).abs() < 1e-9);
        assert_eq!(Stats::of(&[run(10, 1), run(20, 1)]).median_ms, 15.0);
    }

    #[test]
    fn a_failed_run_is_an_error_not_a_timing() {
        // regress: M6-CP1-R1-B1 (a nuni exit 2 or a panic was timed as a fast pass)
        let run = |code| Run { wall: Duration::from_millis(5), max_rss_kib: 1, code };
        assert!(validate("elm", &run(Some(0)), None).is_ok());
        assert!(validate("elm", &run(Some(1)), None).is_err());
        assert!(validate("elm", &run(None), None).is_err());
        let printed = b"A: ok\nB: rejected (types)\n";
        let record = Record::of(printed);
        assert_eq!(record.accepted, 1);
        assert!(validate("nuni", &run(Some(1)), Some((&record, printed))).is_ok());
        assert!(validate("nuni", &run(None), Some((&record, printed))).is_err());
        // An input error or a panic prints nothing a timing could stand for.
        assert!(validate("nuni", &run(Some(2)), Some((&record, printed))).is_err());
        assert!(validate("nuni", &run(Some(101)), Some((&record, printed))).is_err());
        let other = b"A: ok\nB: ok\n";
        assert!(validate("nuni", &run(Some(0)), Some((&record, other))).is_err());
    }

    #[test]
    fn package_dependencies_are_narrowed_to_the_solution() {
        assert_eq!(exact_range("1.0.5"), "1.0.5 <= v < 1.0.6");
        let json = serde_json::json!({
            "type": "package",
            "dependencies": { "elm/core": "1.0.0 <= v < 2.0.0" },
            "test-dependencies": { "elm-explorations/test": "2.0.0 <= v < 3.0.0", "x/unsolved": "1.0.0 <= v < 2.0.0" },
        });
        let solution = [
            ("elm/core".to_owned(), "1.0.5".to_owned()),
            ("elm-explorations/test".to_owned(), "2.2.1".to_owned()),
        ];
        let n = narrowed(&json, &solution, "0.19.2");
        assert_eq!(n["dependencies"]["elm/core"], "1.0.5 <= v < 1.0.6");
        assert_eq!(n["test-dependencies"]["elm-explorations/test"], "2.2.1 <= v < 2.2.2");
        assert!(n["test-dependencies"].get("x/unsolved").is_none());
        assert!(n.get("elm-version").is_none(), "a package's range is left alone");
        let app = serde_json::json!({ "type": "application", "elm-version": "0.19.1" });
        assert_eq!(narrowed(&app, &solution, "0.19.3")["elm-version"], "0.19.3");
        let fill: serde_json::Value =
            serde_json::from_str(&fill_elm_json(&solution, "0.19.2")).unwrap();
        assert_eq!(fill["elm-version"], "0.19.2");
        assert_eq!(fill["dependencies"]["direct"]["elm-explorations/test"], "2.2.1");
    }

    #[test]
    fn a_directory_without_its_marker_is_refused_not_replaced() {
        let root = std::env::temp_dir().join(format!("nuni-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dest = root.join("home");
        publish_once(&dest, "snap", |d| {
            std::fs::write(d.join("f"), "1").map_err(|e| e.to_string())
        })
        .unwrap();
        assert!(is_complete(&dest, "snap") && !is_complete(&dest, "other"));
        // Complete: kept as is, the fill never runs.
        publish_once(&dest, "snap", |_| panic!("not rebuilt")).unwrap();
        // From another snapshot, or half built: refused.
        assert!(publish_once(&dest, "other", |_| Ok(())).unwrap_err().contains("remove it"));
        std::fs::remove_file(dest.join(MARKER)).unwrap();
        assert!(!is_complete(&dest, "snap"));
        assert!(publish_once(&dest, "snap", |_| Ok(())).is_err());
        // A failed fill publishes nothing.
        let failed = root.join("failed");
        assert!(publish_once(&failed, "snap", |_| Err("no".into())).is_err());
        assert!(!failed.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}

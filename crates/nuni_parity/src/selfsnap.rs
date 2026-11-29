//! `nuni_parity self-snapshot record|check` (architecture D21, plan E1): nuni's whole output on
//! fixed inputs, pinned by a committed manifest, so that a later commit's output can be told
//! apart from the baseline's.
//!
//! Every input set is a list of projects, each recorded by `nuni_suite::snapshot::record`.
//! `parity/snapshot.toml` holds the format, the baseline commit (the tree that was recorded),
//! the frozen fuzz copy's hash and one digest per (set, project); for the fuzz set, one per
//! fuzz target. The baseline's per-module digests and, for the sets small enough (at most
//! [`STORE_LIMIT`] bytes of entries), the entries themselves are kept in the main worktree's
//! `target/self-snapshot/<baseline>/`: rebuildable from the baseline commit, so they are not in
//! the cache. The verdict of `check` comes from the manifest alone; the store only shows where
//! a difference is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use nuni_base::hash::Fnv1a;
use nuni_driver::{Options, Project};
use nuni_suite::adversarial::Workload;
use nuni_suite::header::TestCase;
use nuni_suite::snapshot::{Entry, FORMAT};

use crate::corpus::Corpus;

/// A set whose entries pass this many bytes keeps only digests in the store (plan E1, the size
/// rule): its differences are shown by module, and by entry after rebuilding.
const STORE_LIMIT: u64 = 1 << 30;

/// The manifest, relative to the repository root.
pub const MANIFEST: &str = "parity/snapshot.toml";

/// The fuzz targets whose corpora join the snapshot.
const FUZZ_TARGETS: [&str; 2] = ["analyze_no_panic", "parse_roundtrip_wellformed"];

/// An input set.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Set {
    /// `tests/conformance`.
    Conformance,
    /// `tests/bank`.
    Bank,
    /// `nuni_suite::adversarial`'s workloads.
    Adversarial,
    /// The negative suite's elm-format files and mutants.
    Negative,
    /// The corpus members.
    Corpus,
    /// The corpus members, annotation-stripped.
    Stripped,
    /// The frozen fuzz corpora.
    Fuzz,
}

impl Set {
    /// Every set, in the order they are recorded.
    pub const ALL: [Set; 7] = [
        Set::Conformance,
        Set::Bank,
        Set::Adversarial,
        Set::Negative,
        Set::Corpus,
        Set::Stripped,
        Set::Fuzz,
    ];

    /// Its name on the command line and in the manifest.
    pub fn name(self) -> &'static str {
        match self {
            Set::Conformance => "conformance",
            Set::Bank => "bank",
            Set::Adversarial => "adversarial",
            Set::Negative => "negative",
            Set::Corpus => "corpus",
            Set::Stripped => "stripped",
            Set::Fuzz => "fuzz",
        }
    }

    /// The set of a name.
    pub fn parse(s: &str) -> Option<Set> {
        Set::ALL.into_iter().find(|x| x.name() == s)
    }

    /// The manifest key of one of its projects: the fuzz set's projects are summed per target
    /// (88,000 lines would make the manifest megabytes), the others listed one by one.
    fn manifest_key(self, project: &str) -> String {
        match self {
            Set::Fuzz => format!("fuzz/{}", project.split('/').next().unwrap_or(project)),
            _ => format!("{}/{project}", self.name()),
        }
    }
}

/// One project of a set, before loading.
enum Source {
    Suite(TestCase),
    Workload(usize),
    /// A frozen fuzz input: the target and the file.
    Fuzz(&'static str, PathBuf),
    /// An Elm project directory over a package root, optionally annotation-stripped or with one
    /// module's bytes replaced (a mutant).
    Elm {
        dir: PathBuf,
        packages: PathBuf,
        solution: Option<Vec<(String, String)>>,
        strip: bool,
        replace: Option<(String, Vec<u8>)>,
    },
}

struct Input {
    id: String,
    source: Source,
}

/// What a recording needs: the repository, the corpus when a set needs it, and where the
/// frozen fuzz copy is (resolved, and checked against its hash, only when the fuzz set is
/// listed).
struct Ctx {
    repo: PathBuf,
    corpus: Option<Corpus>,
    cache: PathBuf,
    fuzz: String,
    workloads: Vec<Workload>,
}

impl Ctx {
    fn new(run: Run, fuzz: String) -> Ctx {
        let workloads = nuni_suite::adversarial::workloads();
        Ctx { repo: run.repo, corpus: run.corpus, cache: run.cache, fuzz, workloads }
    }

    /// The baseline's side of a drill-down or a store rebuild: `run` in the baseline's
    /// worktree, given the manifest's path. The manifest must be of this recorder's format and
    /// name this tree's commit.
    fn for_baseline(run: Run, path: &Path) -> Result<(Ctx, Manifest), String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let m = Manifest::parse(&text)?;
        if m.format != FORMAT {
            return Err(format!("this recorder is {FORMAT:?}, the manifest's {:?}", m.format));
        }
        let head = git(&run.repo, &["rev-parse", "HEAD"])?.trim().to_owned();
        if head != m.baseline {
            return Err(format!("this tree is {head}, the baseline {}", m.baseline));
        }
        Ok((Ctx::new(run, m.fuzz.clone()), m))
    }

    fn prelude(&self) -> PathBuf {
        self.repo.join("tests/prelude")
    }

    fn corpus(&self) -> Result<&Corpus, String> {
        self.corpus.as_ref().ok_or_else(|| "the corpus set needs the fetched corpus".to_owned())
    }

    /// A set's projects, in a fixed order.
    fn inputs(&self, set: Set) -> Result<Vec<Input>, String> {
        let suite = |dir: &str| -> Result<Vec<Input>, String> {
            let root = self.repo.join(dir);
            let cases = nuni_suite::header::test_cases(&root)
                .map_err(|e| format!("{}: {e}", root.display()))?;
            Ok(cases
                .into_iter()
                .map(|c| {
                    let id = c.path().strip_prefix(&root).unwrap_or(c.path());
                    Input { id: id.display().to_string(), source: Source::Suite(c) }
                })
                .collect())
        };
        match set {
            Set::Conformance => suite("tests/conformance"),
            Set::Bank => suite("tests/bank"),
            Set::Adversarial => Ok((self.workloads.iter().enumerate())
                .map(|(i, w)| Input { id: w.name.to_owned(), source: Source::Workload(i) })
                .collect()),
            Set::Fuzz => {
                let root = frozen_fuzz(&self.cache, &self.fuzz)?;
                let mut out = Vec::new();
                for (target, name, path) in fuzz_files(&root)? {
                    // An input without its flag byte: the target skips it too.
                    let empty = std::fs::metadata(&path).is_ok_and(|m| m.len() == 0);
                    if target == "parse_roundtrip_wellformed" && empty {
                        continue;
                    }
                    out.push(Input {
                        id: format!("{target}/{name}"),
                        source: Source::Fuzz(target, path),
                    });
                }
                Ok(out)
            }
            Set::Corpus | Set::Stripped => {
                let c = self.corpus()?;
                let packages = c.cache.join("src");
                Ok(c.members()?
                    .into_iter()
                    .map(|m| Input {
                        id: m.key.clone(),
                        source: Source::Elm {
                            dir: m.dir,
                            packages: packages.clone(),
                            solution: Some(m.solution),
                            strip: set == Set::Stripped,
                            replace: None,
                        },
                    })
                    .collect())
            }
            Set::Negative => self.negative_inputs(),
        }
    }

    /// The negative suite as `negative check` builds it (its conformance tests are their own
    /// set): elm-format's files and the mutants of `parity/negative.toml`.
    fn negative_inputs(&self) -> Result<Vec<Input>, String> {
        let c = self.corpus()?;
        let text = std::fs::read_to_string(self.repo.join("parity/negative.toml"))
            .map_err(|e| format!("parity/negative.toml: {e}"))?;
        let spec = crate::corpus::negative::parse_spec(&text)?;
        let mut out = Vec::new();
        if let Some((repo, commit)) = &spec.elm_format {
            let (cases, packages, _) = c.elm_format_suite(repo, commit)?;
            for dir in cases {
                let id =
                    format!("elm-format/{}", dir.file_name().expect("a name").to_string_lossy());
                let source = Source::Elm {
                    dir,
                    packages: packages.clone(),
                    solution: None,
                    strip: false,
                    replace: None,
                };
                out.push(Input { id, source });
            }
        }
        let members = c.mutable_members()?;
        let generated = crate::corpus::negative::suite_mutants(&members, &spec)?;
        crate::corpus::negative::check_mutant_manifest(&self.repo, &generated)?;
        for crate::corpus::negative::Generated { id, drawn, .. } in generated {
            let (member, path, bytes) = drawn?;
            out.push(Input {
                id: format!("mutant/{id}"),
                source: Source::Elm {
                    dir: member.dir.clone(),
                    packages: c.cache.join("src"),
                    solution: Some(member.solution.clone()),
                    strip: false,
                    replace: Some((path, bytes)),
                },
            });
        }
        Ok(out)
    }

    fn load(&self, source: &Source) -> Result<Project, String> {
        match source {
            Source::Suite(case) => {
                Ok(nuni_suite::runner::load_case(case, &self.prelude())?.project)
            }
            Source::Workload(i) => Ok(self.workloads[*i].project(&self.prelude())),
            Source::Fuzz(target, path) => {
                let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
                fuzz_project(target, bytes, &self.prelude())
            }
            Source::Elm { dir, packages, solution, strip, replace } => {
                let pkgs =
                    nuni_elm_project::Packages { root: packages, solution: solution.as_deref() };
                let (mut p, _) =
                    nuni_elm_project::load_with(dir, &pkgs).map_err(|e| e.to_string())?;
                // A mutant's module, named as `negative check` names it.
                let mutated = replace.as_ref().map(|(path, bytes)| {
                    let rel = Path::new(path.strip_prefix("src/").unwrap_or(path));
                    (nuni_elm_project::module_name(rel).unwrap_or_default(), bytes)
                });
                if let Some((name, bytes)) = mutated {
                    let root = p.root;
                    let module = p.packages[root].modules.iter_mut().find(|m| m.name == name);
                    module.ok_or_else(|| format!("no module {name} to mutate"))?.bytes =
                        bytes.clone();
                }
                if *strip {
                    crate::corpus::strip_root_annotations(&mut p);
                }
                Ok(p)
            }
        }
    }
}

/// A fuzz input as the target reads it: `analyze_no_panic`'s bytes are `Main`'s source;
/// `parse_roundtrip_wellformed`'s first byte picks the package kind (bit 0 a kernel package,
/// bits 0–1 a package) and the rest is the source.
fn fuzz_project(target: &str, bytes: Vec<u8>, prelude: &Path) -> Result<Project, String> {
    let (name, source) = match target {
        "parse_roundtrip_wellformed" => {
            let Some((&flags, rest)) = bytes.split_first() else {
                return Err("an empty input (the target skips it)".into());
            };
            let name = if flags & 1 != 0 {
                "elm/fuzz"
            } else if flags & 3 != 0 {
                "author/project"
            } else {
                "app"
            };
            (name, rest.to_vec())
        }
        _ => ("app", bytes),
    };
    let mut p = nuni_suite::load::load_file(source, prelude)?;
    let root = p.root;
    p.packages[root].name = name.to_owned();
    Ok(p)
}

/// A directory's files, by name.
fn list_dir(dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    out.sort();
    Ok(out)
}

/// One project's recording: its digest, each module's, and its entries' text.
struct Recorded {
    digest: u64,
    modules: BTreeMap<String, u64>,
    text: String,
}

/// An entry as one line: fields separated by tabs, with `\`, tab and newline escaped.
fn line(project: &str, e: &Entry) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n");
    format!("{}\t{}\t{}\t{}\n", esc(project), esc(&e.module), esc(&e.key), esc(&e.value))
}

fn fnv(text: &str) -> u64 {
    let mut h = Fnv1a::default();
    h.write(text.as_bytes());
    h.finish()
}

/// Records one input; a panic in nuni or the recorder is an error, never an entry.
fn record_one(ctx: &Ctx, input: &Input) -> Result<Recorded, String> {
    let options = Options { threads: 1, ..Options::default() };
    let run = || -> Result<Recorded, String> {
        let project = ctx.load(&input.source)?;
        let entries = nuni_suite::snapshot::record(&project, &options)?;
        let mut text = String::new();
        let mut modules: BTreeMap<String, String> = BTreeMap::new();
        for e in &entries {
            let l = line(&input.id, e);
            modules.entry(e.module.clone()).or_default().push_str(&l);
            text.push_str(&l);
        }
        let modules = modules.into_iter().map(|(m, t)| (m, fnv(&t))).collect();
        Ok(Recorded { digest: fnv(&text), modules, text })
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(r) => r,
        // The panic hook has printed the message.
        Err(_) => Err("the recorder panicked".to_owned()),
    }
}

/// A set's recording: per project its digest and module digests, the entries' size, and the
/// errors.
#[derive(Default)]
struct SetRecord {
    projects: BTreeMap<String, (u64, BTreeMap<String, u64>)>,
    bytes: u64,
    errors: Vec<String>,
}

/// Records `set` with `jobs` workers, writing its entries to `entries` (one line per entry,
/// in completion order) when given.
fn record_set(
    ctx: &Ctx,
    set: Set,
    inputs: &[Input],
    jobs: usize,
    entries: Option<&Path>,
) -> Result<SetRecord, String> {
    if inputs.is_empty() {
        return Err(format!("the {} set has no inputs", set.name()));
    }
    let mut out = SetRecord::default();
    let file = match entries {
        Some(p) => Some(Mutex::new(std::io::BufWriter::new(
            std::fs::File::create(p).map_err(|e| format!("{}: {e}", p.display()))?,
        ))),
        None => None,
    };
    let mut write_error = None;
    crate::corpus::parallel(
        inputs,
        jobs,
        |input| record_one(ctx, input),
        |input, r| match r {
            Ok(r) => {
                out.bytes += r.text.len() as u64;
                if let Some(f) = &file {
                    use std::io::Write as _;
                    if let Err(e) = f.lock().expect("entries").write_all(r.text.as_bytes()) {
                        write_error.get_or_insert(e.to_string());
                    }
                }
                out.projects.insert(input.id.clone(), (r.digest, r.modules));
            }
            Err(e) => out.errors.push(format!("{}/{}: {e}", set.name(), input.id)),
        },
    );
    if let Some(f) = file {
        use std::io::Write as _;
        f.into_inner().expect("entries").flush().map_err(|e| e.to_string())?;
    }
    if let Some(e) = write_error {
        return Err(format!("writing entries: {e}"));
    }
    Ok(out)
}

/// The manifest's digests of a set's recording: one per project, the fuzz set's summed per
/// target over its (input, digest) pairs in order.
fn manifest_digests(set: Set, r: &SetRecord) -> BTreeMap<String, u64> {
    let mut sums: BTreeMap<String, Fnv1a> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (id, (d, _)) in &r.projects {
        let key = set.manifest_key(id);
        if set == Set::Fuzz {
            let h = sums.entry(key).or_default();
            h.write(id.as_bytes());
            h.write(&d.to_le_bytes());
        } else {
            out.insert(key, *d);
        }
    }
    out.extend(sums.into_iter().map(|(k, h)| (k, h.finish())));
    out
}

/// `parity/snapshot.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The recorder's format ([`FORMAT`]).
    pub format: String,
    /// The commit whose tree was recorded.
    pub baseline: String,
    /// The frozen fuzz copy's list hash.
    pub fuzz: String,
    /// The sets whose entries the store keeps.
    pub stored: BTreeSet<String>,
    /// Per `set/project` (for the fuzz set, per target): the digest.
    pub digests: BTreeMap<String, u64>,
}

impl Manifest {
    /// Reads the manifest's text.
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let mut m = Manifest::default();
        let unquote = |v: &str| v.trim().trim_matches('"').to_owned();
        for (n, l) in text.lines().enumerate() {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') || l == "[digests]" {
                continue;
            }
            let (k, v) = l.split_once(" = ").ok_or_else(|| format!("line {}: no `=`", n + 1))?;
            match k {
                "format" => m.format = unquote(v),
                "baseline" => m.baseline = unquote(v),
                "fuzz" => m.fuzz = unquote(v),
                "stored" => {
                    let list = v.trim().trim_start_matches('[').trim_end_matches(']');
                    m.stored = list.split(',').map(unquote).filter(|s| !s.is_empty()).collect();
                }
                _ => {
                    let d = u64::from_str_radix(&unquote(v), 16)
                        .map_err(|_| format!("line {}: a digest is 16 hex digits", n + 1))?;
                    m.digests.insert(unquote(k), d);
                }
            }
        }
        if m.format.is_empty() || m.baseline.is_empty() {
            return Err("the manifest names no format or baseline".into());
        }
        Ok(m)
    }

    /// One set's digests.
    fn digests_of(&self, set: Set) -> BTreeMap<String, u64> {
        let prefix = format!("{}/", set.name());
        self.digests
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(k, &d)| (k.clone(), d))
            .collect()
    }

    /// The manifest's text.
    pub fn render(&self) -> String {
        let stored: Vec<String> = self.stored.iter().map(|s| format!("\"{s}\"")).collect();
        let mut out = format!(
            "# The self-snapshot's baseline (architecture D21, plan E1): written by\n\
             # `nuni_parity self-snapshot record`, read by `self-snapshot check`.\n\
             format = \"{}\"\nbaseline = \"{}\"\nfuzz = \"{}\"\nstored = [{}]\n\n[digests]\n",
            self.format,
            self.baseline,
            self.fuzz,
            stored.join(", ")
        );
        for (k, d) in &self.digests {
            out.push_str(&format!("\"{k}\" = \"{d:016x}\"\n"));
        }
        out
    }
}

/// The fuzz inputs under `root` (a frozen copy, or `fuzz/corpus`): target, name and path, by
/// target and name.
fn fuzz_files(root: &Path) -> Result<Vec<(&'static str, String, PathBuf)>, String> {
    let mut out = Vec::new();
    for target in FUZZ_TARGETS {
        out.extend(list_dir(&root.join(target))?.into_iter().map(|(n, p)| (target, n, p)));
    }
    Ok(out)
}

/// The frozen fuzz copy's list hash: SHA-256 over each input's `target/name` and SHA-256.
fn fuzz_list_hash(root: &Path) -> Result<String, String> {
    let mut list = String::new();
    for (target, name, path) in fuzz_files(root)? {
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        list.push_str(&format!("{target}/{name} {}\n", crate::oracle::sha256_hex(&bytes)));
    }
    Ok(crate::oracle::sha256_hex(list.as_bytes()))
}

/// Freezes `fuzz/corpus`'s targets into `<cache>/snapshot/fuzz/<list hash>/`, never changed
/// once written. Returns the hash.
fn freeze_fuzz(repo: &Path, cache: &Path) -> Result<String, String> {
    let from = repo.join("fuzz/corpus");
    let hash = fuzz_list_hash(&from)?;
    let dest = cache.join("snapshot/fuzz").join(&hash);
    if !dest.exists() {
        crate::oracle::stage_then_publish(&dest, |stage| {
            for target in FUZZ_TARGETS {
                std::fs::create_dir_all(stage.join(target)).map_err(|e| e.to_string())?;
            }
            for (target, name, path) in fuzz_files(&from)? {
                std::fs::copy(&path, stage.join(target).join(&name))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            Ok(())
        })?;
    }
    Ok(hash)
}

/// The frozen copy the manifest names, checked against its hash.
fn frozen_fuzz(cache: &Path, hash: &str) -> Result<PathBuf, String> {
    let dir = cache.join("snapshot/fuzz").join(hash);
    let got = fuzz_list_hash(&dir)?;
    if got != hash {
        return Err(format!("the frozen fuzz copy {} hashes to {got}", dir.display()));
    }
    Ok(dir)
}

/// The main worktree's root (worktrees share its store).
fn main_worktree(repo: &Path) -> Result<PathBuf, String> {
    let out = git(repo, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    Path::new(out.trim())
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "no main worktree".to_owned())
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The store directory of `baseline`.
fn store_dir(repo: &Path, baseline: &str) -> Result<PathBuf, String> {
    Ok(main_worktree(repo)?.join("target/self-snapshot").join(baseline))
}

/// A set's per-module digests, as the store keeps them: `project \t module \t digest`.
fn modules_text(r: &SetRecord) -> String {
    let mut out = String::new();
    for (id, (_, modules)) in &r.projects {
        for (m, d) in modules {
            out.push_str(&format!("{id}\t{m}\t{d:016x}\n"));
        }
    }
    out
}

fn parse_modules(text: &str) -> BTreeMap<String, BTreeMap<String, u64>> {
    let mut out: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    for l in text.lines() {
        let mut f = l.split('\t');
        if let (Some(p), Some(m), Some(d)) = (f.next(), f.next(), f.next())
            && let Ok(d) = u64::from_str_radix(d, 16)
        {
            out.entry(p.to_owned()).or_default().insert(m.to_owned(), d);
        }
    }
    out
}

/// What `record` writes for one set into a store being staged: the module digests and, when
/// small enough, the entries. Returns the record and whether the entries were kept.
fn record_into(
    ctx: &Ctx,
    set: Set,
    jobs: usize,
    stage: &Path,
) -> Result<(SetRecord, bool), String> {
    let entries = stage.join(format!("{}.entries", set.name()));
    let r = record_set(ctx, set, &ctx.inputs(set)?, jobs, Some(&entries))?;
    std::fs::write(stage.join(format!("{}.modules", set.name())), modules_text(&r))
        .map_err(|e| e.to_string())?;
    let keep = r.bytes <= STORE_LIMIT;
    if !keep {
        std::fs::remove_file(&entries).map_err(|e| e.to_string())?;
    }
    Ok((r, keep))
}

/// One set's comparison with the manifest: the differing projects, each with what the store
/// shows about it, and lines that cannot be judged.
struct SetCheck {
    differences: Vec<String>,
    cannot_judge: Vec<String>,
}

/// Compares `set`'s current recording with the manifest, both ways, and explains differences
/// from the store when it has them.
fn check_set(ctx: &Ctx, set: Set, jobs: usize, manifest: &Manifest, store: &Path) -> SetCheck {
    let mut out = SetCheck { differences: Vec::new(), cannot_judge: Vec::new() };
    let inputs = match ctx.inputs(set) {
        Ok(i) => i,
        Err(e) => {
            out.cannot_judge.push(format!("{}: {e}", set.name()));
            return out;
        }
    };
    let r = match record_set(ctx, set, &inputs, jobs, None) {
        Ok(r) => r,
        Err(e) => {
            out.cannot_judge.push(format!("{}: {e}", set.name()));
            return out;
        }
    };
    out.cannot_judge.extend(r.errors.iter().cloned());
    let now = manifest_digests(set, &r);
    let want = manifest.digests_of(set);
    let mut differing = BTreeSet::new();
    for (k, d) in &want {
        match now.get(k) {
            None => out.differences.push(format!("{k}: in the baseline, not recorded now")),
            Some(n) if n != d => {
                differing.insert(k.clone());
            }
            Some(_) => {}
        }
    }
    for (k, d) in now.iter().filter(|(k, _)| !want.contains_key(*k)) {
        out.differences.push(format!("{k}: recorded now ({d:016x}), not in the baseline"));
    }
    if differing.is_empty() {
        return out;
    }
    // Where: the modules whose digests differ from the store's.
    let Ok(text) = std::fs::read_to_string(store.join(format!("{}.modules", set.name()))) else {
        out.differences.extend(differing.iter().map(|k| {
            format!(
                "{k}: differs (no store at {}: `self-snapshot record --baseline-only` rebuilds it)",
                store.display()
            )
        }));
        return out;
    };
    let stored = parse_modules(&text);
    let mut modules: Vec<(String, String)> = Vec::new();
    for (id, (_, now)) in &r.projects {
        if !differing.contains(&set.manifest_key(id)) {
            continue;
        }
        let empty = BTreeMap::new();
        let base = stored.get(id).unwrap_or(&empty);
        let names: BTreeSet<&String> = base.keys().chain(now.keys()).collect();
        let changed = names.into_iter().filter(|m| base.get(*m) != now.get(*m));
        modules.extend(changed.map(|m| (id.clone(), m.clone())));
    }
    // And what: the first modules' entries, the baseline's against the current ones.
    let shown = &modules[..modules.len().min(DETAIL_MODULES)];
    let detail = entry_differences(ctx, set, &inputs, shown, manifest, store, jobs);
    for (id, m) in shown {
        let lines = match &detail {
            Ok(d) => d.get(&(id.clone(), m.clone())).cloned().unwrap_or_default(),
            Err(e) => format!(" (entries not shown: {e})"),
        };
        out.differences.push(format!("{}/{id} {m}: differs{lines}", set.name()));
    }
    if modules.len() > shown.len() {
        let rest = modules.len() - shown.len();
        out.differences.push(format!("{}: {rest} more modules differ", set.name()));
    }
    out
}

/// How many differing modules `check` shows entries of; the rest are counted.
const DETAIL_MODULES: usize = 20;

/// For each `(project, module)` of `shown`: the first entries removed and added since the
/// baseline. The baseline's lines come from the store, read once, or for a set it keeps only
/// digests of, from the baseline's own build ([`baseline_entries`]); the current ones from one
/// recording per project.
fn entry_differences(
    ctx: &Ctx,
    set: Set,
    inputs: &[Input],
    shown: &[(String, String)],
    manifest: &Manifest,
    store: &Path,
    jobs: usize,
) -> Result<BTreeMap<(String, String), String>, String> {
    let wanted: BTreeSet<&(String, String)> = shown.iter().collect();
    let projects: BTreeSet<&String> = shown.iter().map(|(p, _)| p).collect();
    let keep = |l: &str, into: &mut BTreeMap<(String, String), BTreeSet<String>>| {
        let mut f = l.split('\t');
        if let (Some(p), Some(m)) = (f.next(), f.next()) {
            let key = (p.to_owned(), m.to_owned());
            if wanted.contains(&key) {
                into.entry(key).or_default().insert(l.to_owned());
            }
        }
    };
    let mut base = BTreeMap::new();
    if manifest.stored.contains(set.name()) {
        use std::io::BufRead as _;
        let path = store.join(format!("{}.entries", set.name()));
        let file = std::fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for l in std::io::BufReader::new(file).lines() {
            keep(&l.map_err(|e| e.to_string())?, &mut base);
        }
    } else {
        let ids: Vec<&str> = projects.iter().map(|p| p.as_str()).collect();
        for l in baseline_entries(&ctx.repo, manifest, set, &ids, jobs)?.lines() {
            keep(l, &mut base);
        }
    }
    let mut now = BTreeMap::new();
    for input in inputs.iter().filter(|i| projects.contains(&i.id)) {
        for l in record_one(ctx, input)?.text.lines() {
            keep(l, &mut now);
        }
    }
    let empty = BTreeSet::new();
    Ok(shown
        .iter()
        .map(|key| {
            let (b, n) = (base.get(key).unwrap_or(&empty), now.get(key).unwrap_or(&empty));
            let mut lines = String::new();
            for l in b.difference(n).take(3) {
                lines.push_str(&format!("\n    - {l}"));
            }
            for l in n.difference(b).take(3) {
                lines.push_str(&format!("\n    + {l}"));
            }
            (key.clone(), lines)
        })
        .collect())
}

/// The baseline commit's own `nuni_parity`, built in a worktree at that commit (one for the
/// repository, under the main worktree's `target/self-snapshot`). Returns it and the worktree.
fn baseline_build(
    repo: &Path,
    manifest: &Manifest,
    jobs: usize,
) -> Result<(PathBuf, PathBuf), String> {
    let main = main_worktree(repo)?;
    let tree = main.join("target/self-snapshot/worktree");
    if tree.exists() {
        git(&tree, &["checkout", "--detach", "--quiet", &manifest.baseline])?;
    } else {
        let path = tree.to_string_lossy().into_owned();
        git(repo, &["worktree", "add", "--detach", "--quiet", &path, &manifest.baseline])?;
    }
    let target = main.join("target/self-snapshot/build");
    let status = Command::new("cargo")
        .args(["build", "--release", "-q", "-j", &jobs.to_string(), "-p", "nuni_parity"])
        .env("CARGO_TARGET_DIR", &target)
        .current_dir(&tree)
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if !status.success() {
        return Err(format!("building the baseline {} failed", manifest.baseline));
    }
    Ok((target.join("release/nuni_parity"), tree))
}

/// Runs the baseline's own build in its worktree: `self-snapshot <step…> <manifest> <rest…>`
/// (the arguments every baseline since E1 takes). Returns its output.
fn run_baseline(
    repo: &Path,
    manifest: &Manifest,
    jobs: usize,
    step: &[&str],
    rest: &[String],
) -> Result<String, String> {
    let (bin, tree) = baseline_build(repo, manifest, jobs)?;
    let path = repo.join(MANIFEST).canonicalize().map_err(|e| e.to_string())?;
    let out = Command::new(bin)
        .arg("self-snapshot")
        .args(step)
        .arg(&path)
        .args(rest)
        .current_dir(&tree)
        .output()
        .map_err(|e| format!("the baseline's build: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("the baseline's recorder: {}", why.trim()));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

/// Some of a set's projects' entries as the baseline records them (`self-snapshot entries`).
fn baseline_entries(
    repo: &Path,
    manifest: &Manifest,
    set: Set,
    projects: &[&str],
    jobs: usize,
) -> Result<String, String> {
    let mut rest = vec!["--set".to_owned(), set.name().to_owned()];
    for p in projects {
        rest.extend(["--project".to_owned(), (*p).to_owned()]);
    }
    run_baseline(repo, manifest, jobs, &["entries"], &rest)
}

/// `self-snapshot entries <manifest> --set S --project P…` (internal: the baseline's side of
/// [`baseline_entries`]): the named projects' entries, recorded in this tree.
pub fn print_entries(run: Run, manifest: &Path, projects: &[&str]) -> Result<String, String> {
    let [set] = run.sets[..] else { return Err("entries takes one --set".into()) };
    let (ctx, _) = Ctx::for_baseline(run, manifest)?;
    let mut out = String::new();
    for input in ctx.inputs(set)?.iter().filter(|i| projects.contains(&i.id.as_str())) {
        out.push_str(&record_one(&ctx, input)?.text);
    }
    Ok(out)
}

/// What both commands are given.
pub struct Run {
    /// The repository root.
    pub repo: PathBuf,
    /// `$NUNI_CACHE`, where the frozen fuzz copy lives.
    pub cache: PathBuf,
    /// The corpus, for the corpus, stripped and negative sets (`None` when it is not fetched).
    pub corpus: Option<Corpus>,
    /// Workers.
    pub jobs: usize,
    /// The sets to check, or (with `--baseline-only`) to rebuild; empty for all.
    pub sets: Vec<Set>,
}

impl Run {
    fn sets(&self) -> Vec<Set> {
        if self.sets.is_empty() { Set::ALL.to_vec() } else { self.sets.clone() }
    }

    fn manifest(&self) -> Result<Manifest, String> {
        let path = self.repo.join(MANIFEST);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("{}: {e} (run `self-snapshot record` first)", path.display()))?;
        Manifest::parse(&text)
    }
}

/// `self-snapshot record [--refreeze-fuzz]`: records every set at HEAD, which must be clean
/// but for the manifest, and writes the manifest (baseline HEAD) and the store.
pub fn record(run: Run, refreeze_fuzz: bool) -> Result<String, String> {
    let dirty: Vec<String> = git(&run.repo, &["status", "--porcelain"])?
        .lines()
        .filter(|l| !l.ends_with(MANIFEST))
        .map(str::to_owned)
        .collect();
    if !dirty.is_empty() {
        return Err(format!(
            "the tree is dirty (the baseline must be a commit):\n{}",
            dirty.join("\n")
        ));
    }
    let head = git(&run.repo, &["rev-parse", "HEAD"])?.trim().to_owned();
    let old = run.manifest().ok();
    let fuzz = match (&old, refreeze_fuzz) {
        (Some(m), false) if !m.fuzz.is_empty() => m.fuzz.clone(),
        _ => freeze_fuzz(&run.repo, &run.cache)?,
    };
    // Checked before recording: the fuzz set is recorded last, after minutes of the others.
    frozen_fuzz(&run.cache, &fuzz)?;
    let store = store_dir(&run.repo, &head)?;
    let repo = run.repo.clone();
    let mut manifest = Manifest {
        format: FORMAT.into(),
        baseline: head.clone(),
        fuzz: fuzz.clone(),
        ..Manifest::default()
    };
    let jobs = run.jobs;
    let ctx = Ctx::new(run, fuzz);
    let mut report = String::new();
    // A store of this commit left by an earlier, interrupted or repeated record is replaced
    // (the store is rebuildable; it is in `target/`, not the cache).
    if store.exists() {
        std::fs::remove_dir_all(&store).map_err(|e| format!("{}: {e}", store.display()))?;
    }
    std::fs::create_dir_all(store.parent().expect("a parent")).map_err(|e| e.to_string())?;
    crate::oracle::stage_then_publish(&store, |stage| {
        std::fs::create_dir_all(stage).map_err(|e| e.to_string())?;
        for set in Set::ALL {
            let started = std::time::Instant::now();
            let (r, kept) = record_into(&ctx, set, jobs, stage)?;
            if let Some(e) = r.errors.first() {
                return Err(format!("{} recording errors; the first: {e}", r.errors.len()));
            }
            if kept {
                manifest.stored.insert(set.name().to_owned());
            }
            manifest.digests.extend(manifest_digests(set, &r));
            report.push_str(&format!(
                "{}: {} projects, {} bytes of entries ({}), {:.0?}\n",
                set.name(),
                r.projects.len(),
                r.bytes,
                if kept { "stored" } else { "digests only" },
                started.elapsed()
            ));
        }
        Ok(())
    })?;
    crate::corpus::fetch::write_atomic(&repo.join(MANIFEST), manifest.render().as_bytes())?;
    prune_store(&repo, &head, old.as_ref().map(|m| m.baseline.as_str()))?;
    report
        .push_str(&format!("baseline {head}: {} digests in {MANIFEST}\n", manifest.digests.len()));
    Ok(report)
}

/// Keeps only the current and the previous baseline's stores (they live in `target/`, and
/// are rebuildable).
fn prune_store(repo: &Path, current: &str, previous: Option<&str>) -> Result<(), String> {
    let root = main_worktree(repo)?.join("target/self-snapshot");
    for (name, path) in list_dirs(&root)? {
        // Only commit-named directories are stores (`worktree` and `build` are not).
        let keep = name == current || Some(name.as_str()) == previous;
        if !keep && name.len() == 40 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
            std::fs::remove_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

fn list_dirs(dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Ok(Vec::new()) };
    Ok(rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect())
}

/// `self-snapshot record --baseline-only [--set S]…`: rebuilds the store of the manifest's
/// baseline, by the baseline's own binary in a worktree at that commit.
pub fn rebuild_store(run: Run) -> Result<String, String> {
    let m = run.manifest()?;
    let mut rest = vec!["--jobs".to_owned(), run.jobs.to_string()];
    for s in &run.sets {
        rest.extend(["--set".to_owned(), s.name().to_owned()]);
    }
    let out = run_baseline(&run.repo, &m, run.jobs, &["record", "--into-store"], &rest)?;
    Ok(format!("{out}rebuilt the store of {}\n", m.baseline))
}

/// The baseline's side of [`rebuild_store`] (`--into-store <manifest>`): records the sets in
/// this tree, which must be the manifest's baseline, and publishes each set's store files
/// only when every digest matches the manifest.
pub fn record_into_store(run: Run, manifest: &Path) -> Result<String, String> {
    let (sets, jobs) = (run.sets(), run.jobs);
    let (ctx, m) = Ctx::for_baseline(run, manifest)?;
    let store = store_dir(&ctx.repo, &m.baseline)?;
    std::fs::create_dir_all(&store).map_err(|e| e.to_string())?;
    let mut out = String::new();
    for set in sets {
        // Staged apart, so a failed set leaves nothing in the store.
        let stage = crate::oracle::stage_path(&store.join(set.name()));
        std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
        let recorded = record_into(&ctx, set, jobs, &stage).and_then(|(r, _)| {
            if manifest_digests(set, &r) != m.digests_of(set) || !r.errors.is_empty() {
                return Err(format!(
                    "{}: this tree does not record the manifest's digests",
                    set.name()
                ));
            }
            for (name, path) in list_dir(&stage)? {
                if name.ends_with(".entries") && !m.stored.contains(set.name()) {
                    continue;
                }
                std::fs::rename(&path, store.join(&name)).map_err(|e| e.to_string())?;
            }
            Ok(r.projects.len())
        });
        let _ = std::fs::remove_dir_all(&stage);
        out.push_str(&format!("{}: {} projects\n", set.name(), recorded?));
    }
    Ok(out)
}

/// `self-snapshot check [--set S]…`: the current tree against the manifest. Returns the
/// report and the exit code: 1 on a difference, else 2 when something could not be judged
/// (a missing input, a fuzz copy or format mismatch, a recorder error), else 0.
pub fn check(run: Run) -> (String, u8) {
    let mut out = String::new();
    let m = match run.manifest() {
        Ok(m) => m,
        Err(e) => return (format!("CANNOT JUDGE {e}\n"), 2),
    };
    if m.format != FORMAT {
        let e = format!("the manifest is {:?}, this recorder {FORMAT:?} (re-record)", m.format);
        return (format!("CANNOT JUDGE {e}\n"), 2);
    }
    let (sets, jobs) = (run.sets(), run.jobs);
    let store = store_dir(&run.repo, &m.baseline).unwrap_or_default();
    let ctx = Ctx::new(run, m.fuzz.clone());
    let (mut differences, mut cannot) = (0, 0);
    for set in sets {
        let c = check_set(&ctx, set, jobs, &m, &store);
        for d in &c.differences {
            out.push_str(&format!("DIFFERS {d}\n"));
        }
        for d in &c.cannot_judge {
            out.push_str(&format!("CANNOT JUDGE {d}\n"));
        }
        differences += c.differences.len();
        cannot += c.cannot_judge.len();
    }
    out.push_str(&format!(
        "self-snapshot check against {}: {differences} differences, {cannot} cannot be judged\n",
        m.baseline
    ));
    let code = if differences > 0 {
        1
    } else if cannot > 0 {
        2
    } else {
        0
    };
    (out, code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_round_trips() {
        let mut m = Manifest {
            format: FORMAT.into(),
            baseline: "abc".into(),
            fuzz: "f00".into(),
            ..Manifest::default()
        };
        m.stored.insert("bank".into());
        m.digests.insert("bank/names/1-0".into(), 0xdead_beef);
        assert_eq!(Manifest::parse(&m.render()), Ok(m));
    }

    #[test]
    fn fuzz_inputs_load_as_their_targets_do() {
        let prelude = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
        let name = |target: &str, bytes: &[u8]| {
            let p = fuzz_project(target, bytes.to_vec(), &prelude).expect("loads");
            p.packages[p.root].name.clone()
        };
        assert_eq!(name("parse_roundtrip_wellformed", b"\x00x = 1"), "app");
        assert_eq!(name("parse_roundtrip_wellformed", b"\x01x = 1"), "elm/fuzz");
        assert_eq!(name("parse_roundtrip_wellformed", b"\x02x = 1"), "author/project");
        assert_eq!(name("analyze_no_panic", b""), "app");
        assert!(fuzz_project("parse_roundtrip_wellformed", Vec::new(), &prelude).is_err());
        let p = fuzz_project("parse_roundtrip_wellformed", b"\x00x = 1".to_vec(), &prelude)
            .expect("loads");
        assert_eq!(p.packages[p.root].modules[0].bytes, b"x = 1");
    }

    #[test]
    fn entries_escape_their_separators() {
        let e = Entry { module: "m".into(), key: "k".into(), value: "a\tb\nc\\".into() };
        assert_eq!(line("p", &e), "p\tm\tk\ta\\tb\\nc\\\\\n");
    }
}

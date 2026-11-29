//! Running the official elm 0.19.1 compiler as an oracle, reproducibly and offline.
//!
//! - **Binary.** Downloaded once from the 0.19.1 GitHub release, gunzipped, and verified
//!   against a pinned SHA-256 of the *gunzipped* binary before it is published to
//!   `$NUNI_CACHE/bin/elm-0.19.1`.
//! - **Environment.** `ELM_HOME=$NUNI_CACHE/elm-home`, holding a one-time copy of the user's
//!   `~/.elm/0.19.1` (elm resolves packages at `$ELM_HOME/<version>/packages`,
//!   `builder/src/Stuff.hs:166-179`). Every run is `unshare -rn` (no network) with a timeout,
//!   so a missing package fails instead of downloading.
//! - **Inputs.** Each run copies the project into a fresh directory without `elm-stuff/`,
//!   applies the variant (`pristine`, or `rewrite-exposing`: every module header becomes
//!   `exposing (..)`), and runs `elm make <paths> --output=/dev/null --report=json`.
//! - **Cache.** Content-addressed by the binary hash and a hash of the exact bytes handed to
//!   elm (after the rewrite, `elm.json` included), the variant, the invocation and the runner
//!   version. An entry holds the raw outcome: exit code, report, and every `.elmi`/`.elmo`
//!   produced. Only verdict-bearing outcomes are cached: exit 0; exit 1 with a
//!   `compile-errors` report; and an `error` report titled `IMPORT CYCLE`. Anything else is an
//!   [`OracleError::Failure`] and is never cached.
//! - **Publication.** Every persistent write stages in a uniquely named directory beside its
//!   destination and is published with `rename`; a destination that already exists counts
//!   as success, so concurrent cold runs are safe.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The pinned SHA-256 of the gunzipped elm 0.19.1 linux-x64 binary.
pub const ELM_0_19_1_SHA256: &str =
    "f8f12a61a61f64ac71a85d57284cc4d14fb81f1cbebb8b150839d9731034092e";
const ELM_0_19_1_URL: &str =
    "https://github.com/elm/compiler/releases/download/0.19.1/binary-for-linux-64-bit.gz";
/// Bumped whenever what the runner does changes, so old cache entries are not reused.
pub const RUNNER_VERSION: &str = "nuni-oracle-1";
/// The per-run timeout.
pub const TIMEOUT: Duration = Duration::from_secs(60);

/// Why the oracle could not give an answer.
#[derive(Debug)]
pub enum OracleError {
    /// The oracle cannot run on this machine (not Linux x86-64). Tests skip visibly unless
    /// `NUNI_REQUIRE_ORACLE=1`.
    Unavailable(String),
    /// A run produced no verdict (timeout, crash, network, unexpected report). Never cached.
    Failure(String),
    /// Setting up the oracle failed (IO, download, checksum).
    Setup(String),
}

impl std::fmt::Display for OracleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OracleError::Unavailable(s) => write!(f, "oracle unavailable: {s}"),
            OracleError::Failure(s) => write!(f, "oracle-failure: {s}"),
            OracleError::Setup(s) => write!(f, "oracle setup failed: {s}"),
        }
    }
}

impl std::error::Error for OracleError {}

fn setup<E: std::fmt::Display>(what: &str) -> impl FnOnce(E) -> OracleError + '_ {
    move |e| OracleError::Setup(format!("{what}: {e}"))
}

/// Which source the oracle sees.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Variant {
    /// The project as written: verdicts and errors come from here.
    Pristine,
    /// Every module header rewritten to `exposing (..)`: types come from here.
    RewriteExposing,
    /// Every top-level annotation removed ([`strip_annotations`]): the stripped corpus's
    /// verdicts (M4-D3: top-level and `let` annotations).
    StrippedAnnotations,
    /// Stripped, then rewritten to `exposing (..)`: the stripped corpus's types.
    StrippedRewrite,
}

impl Variant {
    /// Every variant.
    pub const ALL: [Variant; 4] = [
        Variant::Pristine,
        Variant::RewriteExposing,
        Variant::StrippedAnnotations,
        Variant::StrippedRewrite,
    ];

    /// The variant [`Variant::name`] names.
    pub fn parse(name: &str) -> Option<Variant> {
        Variant::ALL.into_iter().find(|v| v.name() == name)
    }

    /// Its name, as in the cache key's variant list and `corpus build --variant`.
    pub fn name(self) -> &'static str {
        match self {
            Variant::Pristine => "pristine",
            Variant::RewriteExposing => "rewrite-exposing",
            Variant::StrippedAnnotations => "stripped-annotations",
            Variant::StrippedRewrite => "stripped-rewrite",
        }
    }

    /// Whether this variant strips annotations.
    pub fn stripped(self) -> bool {
        matches!(self, Variant::StrippedAnnotations | Variant::StrippedRewrite)
    }

    /// Whether this variant rewrites headers to `exposing (..)`.
    pub fn rewritten(self) -> bool {
        matches!(self, Variant::RewriteExposing | Variant::StrippedRewrite)
    }
}

/// Removes every type annotation, top-level and `let` alike (M4-D3: a `let` annotation left
/// behind would name the removed top-level annotation's variables, which escape; elm 0.19.1
/// crashes there). Each `Annotation` node of nuni's CST is cut from its first token up to the
/// definition's name, so the name takes the annotation's column (layout is kept) and nothing
/// else moves: comments, strings and record types are untouched. A file with syntax errors is
/// left as it is. `None` when nothing changes. The oracle and nuni see exactly these bytes
/// (the stripped corpus, M4).
pub fn strip_annotations(src: &str) -> Option<String> {
    let tree = strip_tree(src)?;
    let toks = &tree.tokens;
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    for (k, n) in tree.nodes.iter().enumerate() {
        if n.kind != nuni_syntax::SyntaxKind::Annotation {
            continue;
        }
        let id = <nuni_syntax::NodeId as nuni_base::Idx>::from_usize(k);
        let (Some(first), Some(last)) = (tree.first_significant(id), tree.last_significant(id))
        else {
            continue;
        };
        // The next significant token: the annotated definition's name.
        let next = (last + 1..toks.kind.len() as u32)
            .find(|&t| !toks.kind[t as usize].is_trivia())
            .unwrap_or(toks.kind.len() as u32);
        cuts.push((toks.start[first as usize] as usize, toks.start[next as usize] as usize));
    }
    if cuts.is_empty() {
        return None;
    }
    cuts.sort_unstable();
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for (a, b) in cuts {
        out.push_str(&src[at..a]);
        at = b;
    }
    out.push_str(&src[at..]);
    Some(out)
}

/// The CST [`strip_annotations`] works on; `None` when nuni's parser reports anything (the
/// file is then left as it is).
fn strip_tree(src: &str) -> Option<nuni_syntax::SyntaxTree> {
    let text = nuni_syntax::SourceText::new(src.as_bytes().to_vec()).ok()?;
    let file = nuni_base::FileId(0);
    // Kernel parsing accepts `infix` declarations; outside a package, ports are fine.
    let opts = nuni_syntax::ParseOptions { package: false, kernel: true };
    let (tree, _) = nuni_syntax::parse(nuni_syntax::lex(&text, file), file, opts);
    tree.diagnostics.is_empty().then_some(tree)
}

/// Whether [`strip_annotations`] can strip `src` (nuni parses it cleanly).
pub fn strippable(src: &str) -> bool {
    strip_tree(src).is_some()
}

/// A raw oracle outcome, as cached.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// The process exit code.
    pub exit: i32,
    /// The parsed `--report=json` output, `null` on success.
    pub report: serde_json::Value,
    /// `.elmi` bytes by file name (`Foo-Bar.elmi`), read back from the cache directory.
    #[serde(skip)]
    pub elmi: BTreeMap<String, Vec<u8>>,
    /// `.elmo` bytes by file name.
    #[serde(skip)]
    pub elmo: BTreeMap<String, Vec<u8>>,
    /// Whether this outcome was served from the cache rather than a fresh run.
    #[serde(skip)]
    pub cached: bool,
}

/// The harness cache root: `$NUNI_CACHE`, or `~/.cache/nuni`.
pub fn default_cache_root() -> Result<PathBuf, OracleError> {
    if let Some(p) = std::env::var_os("NUNI_CACHE") {
        return Ok(PathBuf::from(p));
    }
    let home =
        std::env::var_os("HOME").ok_or_else(|| OracleError::Setup("HOME is not set".into()))?;
    Ok(PathBuf::from(home).join(".cache/nuni"))
}

static STAGE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A fresh, uniquely named path beside `dest` (unique across the threads of one process):
/// every persistent harness write is staged here, then renamed into place.
pub(crate) fn stage_path(dest: &Path) -> PathBuf {
    let n = STAGE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = dest.file_name().and_then(|s| s.to_str()).unwrap_or("x");
    dest.with_file_name(format!(".{name}.stage-{}-{n}", std::process::id()))
}

/// Whether `name` is a staging name [`stage_path`] makes (a run killed while staging leaves
/// one).
pub(crate) fn is_stage(name: &str) -> bool {
    name.starts_with('.') && name.contains(".stage-")
}

/// Renames `staged` to `dest`. An existing destination is success (another writer won the
/// race, and its copy is equivalent); the staged copy is removed.
pub(crate) fn rename_into(staged: &Path, dest: &Path) -> Result<(), String> {
    match std::fs::rename(staged, dest) {
        Ok(()) => Ok(()),
        Err(_) if dest.exists() => {
            let _ = if staged.is_dir() {
                std::fs::remove_dir_all(staged)
            } else {
                std::fs::remove_file(staged)
            };
            Ok(())
        }
        Err(e) => Err(format!("publishing {}: {e}", dest.display())),
    }
}

/// Builds a directory at a fresh stage beside `dest` with `fill`, then publishes it with
/// [`rename_into`]; a failed `fill` leaves nothing behind.
pub(crate) fn stage_then_publish(
    dest: &Path,
    fill: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let staged = stage_path(dest);
    if let Err(e) = fill(&staged) {
        let _ = std::fs::remove_dir_all(&staged);
        return Err(e);
    }
    rename_into(&staged, dest)
}

/// [`rename_into`], as an oracle setup error.
fn publish(staged: &Path, dest: &Path) -> Result<(), OracleError> {
    rename_into(staged, dest).map_err(OracleError::Setup)
}

/// The SHA-256 of `bytes`, lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether the oracle can run here at all.
pub fn platform_supported() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

/// The oracle, rooted at a cache directory.
#[derive(Clone, Debug)]
pub struct Oracle {
    /// The cache root (`$NUNI_CACHE` by default).
    pub root: PathBuf,
    /// The verified binary, once checked (the check reads and hashes 28 MB).
    binary: std::sync::OnceLock<PathBuf>,
    /// Whether `unshare -rn` works, once checked.
    unshare: std::sync::OnceLock<bool>,
    /// Test hook: fail after staging a cache entry but before publishing it, to check that an
    /// interrupted write leaves no entry. Always `false` outside tests.
    pub fail_before_publish: bool,
}

impl Oracle {
    /// The oracle at the default cache root.
    pub fn from_env() -> Result<Self, OracleError> {
        Ok(Oracle::new(default_cache_root()?))
    }

    /// The oracle rooted at `root`.
    pub fn new(root: PathBuf) -> Self {
        Oracle {
            root,
            binary: std::sync::OnceLock::new(),
            unshare: std::sync::OnceLock::new(),
            fail_before_publish: false,
        }
    }

    /// The verified elm 0.19.1 binary, downloading it on first use. Verified once per oracle.
    pub fn ensure_binary(&self) -> Result<PathBuf, OracleError> {
        if let Some(p) = self.binary.get() {
            return Ok(p.clone());
        }
        let p = self.fetch_binary()?;
        Ok(self.binary.get_or_init(|| p).clone())
    }

    /// Whether `unshare -rn` works, checked once per oracle.
    fn unshare_checked(&self) -> bool {
        *self.unshare.get_or_init(unshare_available)
    }

    fn fetch_binary(&self) -> Result<PathBuf, OracleError> {
        self.fetch_release("0.19.1", ELM_0_19_1_URL, ELM_0_19_1_SHA256)
    }

    /// The binary of elm `version` in `$NUNI_CACHE/bin/elm-<version>`, downloaded from `url`
    /// (a gzipped linux-x64 binary) on first use and verified against `sha256`, the hash of
    /// the gunzipped binary.
    pub fn fetch_release(
        &self,
        version: &str,
        url: &str,
        sha256: &str,
    ) -> Result<PathBuf, OracleError> {
        // One download at a time in this process: a concurrent writer could otherwise hold a
        // write descriptor that a forked child inherits while another thread execs (ETXTBSY).
        static DOWNLOAD: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
        if !platform_supported() {
            return Err(OracleError::Unavailable(format!(
                "the elm {version} binary needs Linux x86-64"
            )));
        }
        let dir = self.root.join("bin");
        std::fs::create_dir_all(&dir).map_err(setup("creating bin dir"))?;
        let dest = dir.join(format!("elm-{version}"));
        if dest.exists() {
            let bytes = std::fs::read(&dest).map_err(setup("reading cached binary"))?;
            if sha256_hex(&bytes) == sha256 {
                return Ok(dest);
            }
            return Err(OracleError::Setup(format!(
                "{} exists but fails its checksum; delete it",
                dest.display()
            )));
        }
        let what = format!("downloading elm {version}");
        let mut gz = Vec::new();
        ureq::get(url)
            .call()
            .map_err(setup(&what))?
            .into_body()
            .into_reader()
            .read_to_end(&mut gz)
            .map_err(setup(&what))?;
        let mut bin = Vec::new();
        flate2::read::GzDecoder::new(&gz[..])
            .read_to_end(&mut bin)
            .map_err(setup(&format!("gunzipping elm {version}")))?;
        let got = sha256_hex(&bin);
        if got != sha256 {
            return Err(OracleError::Setup(format!("elm {version} checksum mismatch: got {got}")));
        }
        let staged = stage_path(&dest);
        std::fs::write(&staged, &bin).map_err(setup("writing binary"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
                .map_err(setup("chmod"))?;
        }
        publish(&staged, &dest)?;
        Ok(dest)
    }
}

fn copy_tree(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        if skip(&path) {
            continue;
        }
        let target = to.join(entry.file_name());
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_tree(&path, &target, skip)?;
        } else if ty.is_file() {
            std::fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

impl Oracle {
    /// The isolated `ELM_HOME`, seeded once from the user's `~/.elm/0.19.1` (or
    /// `$ELM_HOME/0.19.1`).
    pub fn ensure_elm_home(&self) -> Result<PathBuf, OracleError> {
        let home = self.root.join("elm-home");
        let dest = home.join("0.19.1");
        if dest.exists() {
            return Ok(home);
        }
        let source = crate::user_elm_home()
            .ok_or_else(|| OracleError::Setup("cannot locate ~/.elm".into()))?
            .join("0.19.1");
        if !source.join("packages").exists() {
            return Err(OracleError::Setup(format!(
                "{} has no packages to seed ELM_HOME from",
                source.display()
            )));
        }
        std::fs::create_dir_all(&home).map_err(setup("creating elm-home"))?;
        let staged = stage_path(&dest);
        copy_tree(&source, &staged, &|p| p.file_name().is_some_and(|n| n == "lock"))
            .map_err(setup("seeding ELM_HOME"))?;
        publish(&staged, &dest)?;
        Ok(home)
    }
}

/// Whether `unshare -rn` works here (user namespaces enabled).
pub fn unshare_available() -> bool {
    Command::new("unshare")
        .args(["-rn", "true"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod variant_tests {
    use super::Variant;

    #[test]
    fn every_variant_parses_from_its_name() {
        for v in Variant::ALL {
            assert_eq!(Variant::parse(v.name()), Some(v));
        }
        assert_eq!(Variant::parse("stripped"), None);
    }
}

#[cfg(test)]
mod strip_tests {
    #[test]
    fn strips_top_level_and_let_annotations() {
        let src = "port module M exposing (..)\n\n\nf :\n    Int\n    -> Int\nf x =\n    let\n        g : Int\n        g =\n            x\n    in\n    g\n\n\nport out : Int -> Cmd msg\n\n\nx = 1 :: []\n";
        let want = "port module M exposing (..)\n\n\nf x =\n    let\n        g =\n            x\n    in\n    g\n\n\nport out : Int -> Cmd msg\n\n\nx = 1 :: []\n";
        assert_eq!(super::strip_annotations(src).as_deref(), Some(want));
        assert_eq!(super::strip_annotations("module M exposing (x)\n\n\nx =\n    1\n"), None);
    }

    /// The shapes a line-based strip corrupted (CP6 review B2, B3): record fields not starting
    /// a line with `{`/`,`, `name:` inside a multi-line string, an annotation on the `let` line.
    #[test]
    fn strips_only_annotations() {
        let keep = "module M exposing (..)\n\n\ntype alias R =\n    { -- note\n      edges : Int\n    , {- c -} w : Int\n    }\n\n\ns =\n    \"\"\"\nwidth: \"\"\"\n";
        assert_eq!(super::strip_annotations(keep), None);
        let src = "module M exposing (..)\n\n\nf x =\n    let aux : Int -> Int\n        aux y = y\n    in\n    aux x\n";
        let want = "module M exposing (..)\n\n\nf x =\n    let aux y = y\n    in\n    aux x\n";
        assert_eq!(super::strip_annotations(src).as_deref(), Some(want));
        // A file nuni cannot parse is left alone.
        assert_eq!(super::strip_annotations("module M exposing (..)\n\n\nf : Int\nf = (\n"), None);
    }
}

/// Rewrites a module header's exposing list to `(..)`. Returns `None` when the file has no
/// `module` header (it is passed through unchanged).
pub fn rewrite_exposing(src: &str) -> Option<String> {
    let bytes = src.as_bytes();
    // The header is the first `module`/`port module`/`effect module` at the start of a line.
    let mut at = 0;
    let header = loop {
        let line = &src[at..];
        let trimmed_kw =
            ["module ", "port module ", "effect module "].iter().any(|k| line.starts_with(k));
        if trimmed_kw {
            break at;
        }
        at += line.find('\n')? + 1;
    };
    let exp = header + src[header..].find("exposing")?;
    let open = exp + src[exp..].find('(')?;
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(format!("{}(..){}", &src[..open], &src[i + 1..]));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// A project as handed to the oracle: its files (relative paths → bytes) after the variant.
struct Input {
    files: BTreeMap<String, Vec<u8>>,
}

/// The source directories `elm.json` names (`src` for a package), or `None` when it cannot be
/// read (Elm then judges the project itself). A directory that escapes the project is an error.
fn source_dirs(dir: &Path) -> Result<Option<Vec<String>>, OracleError> {
    let Ok(text) = std::fs::read(dir.join("elm.json")) else { return Ok(None) };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&text) else { return Ok(None) };
    source_dirs_of(&json).map_err(OracleError::Setup)
}

/// The source directories an `elm.json` names (`src` for a package), or `None` when it is
/// neither an application nor a package. A directory outside the project is an error.
pub(crate) fn source_dirs_of(json: &serde_json::Value) -> Result<Option<Vec<String>>, String> {
    let dirs: Vec<String> = match json.get("type").and_then(|t| t.as_str()) {
        Some("package") => vec!["src".to_owned()],
        Some("application") => match json.get("source-directories").and_then(|d| d.as_array()) {
            Some(ds) => ds.iter().filter_map(|d| d.as_str().map(str::to_owned)).collect(),
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    for d in &dirs {
        let p = Path::new(d);
        if p.is_absolute()
            || p.components().any(|c| {
                !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir)
            })
        {
            return Err(format!("source directory {d:?} escapes the project"));
        }
    }
    Ok(Some(dirs))
}

#[cfg(test)]
fn read_project(dir: &Path, variant: Variant) -> Result<Input, OracleError> {
    read_project_only(dir, variant, None)
}

/// [`read_project`], rewriting only the file at `only` (relative to `dir`) when the variant
/// rewrites headers: D12's per-module fallback, for a module whose whole-project rewrite
/// failed (exposing everything makes names ambiguous in importers).
fn read_project_only(
    dir: &Path,
    variant: Variant,
    only: Option<&str>,
) -> Result<Input, OracleError> {
    /// Collects files under `from` whose extension `keep` accepts, keyed relative to `root`.
    fn walk(
        root: &Path,
        from: &Path,
        keep: &dyn Fn(&Path) -> bool,
        out: &mut BTreeMap<String, Vec<u8>>,
    ) -> std::io::Result<()> {
        let mut entries: Vec<_> = std::fs::read_dir(from)?.collect::<Result<_, _>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            if path.file_name().is_some_and(|n| n == "elm-stuff") {
                continue;
            }
            // Symlinks are never followed: a checkout must not read files outside itself.
            let ty = std::fs::symlink_metadata(&path)?.file_type();
            if ty.is_symlink() {
                continue;
            }
            if ty.is_dir() {
                walk(root, &path, keep, out)?;
            } else if keep(&path) {
                let rel =
                    path.strip_prefix(root).expect("under root").to_string_lossy().into_owned();
                out.insert(rel, std::fs::read(&path)?);
            }
        }
        Ok(())
    }
    let ext = |p: &Path, e: &str| p.extension().is_some_and(|x| x == e);
    let mut files = BTreeMap::new();
    match source_dirs(dir)? {
        // `elm.json` plus its source directories: modules and kernel JavaScript.
        Some(dirs) => {
            files.insert(
                "elm.json".to_owned(),
                std::fs::read(dir.join("elm.json")).map_err(setup("reading elm.json"))?,
            );
            for d in dirs {
                let from = dir.join(&d);
                if from.is_dir() {
                    walk(dir, &from, &|p| ext(p, "elm") || ext(p, "js"), &mut files)
                        .map_err(setup("reading project"))?;
                }
            }
        }
        // An unreadable `elm.json`: hand Elm every `.elm` and `.json` file to judge.
        None => walk(dir, dir, &|p| ext(p, "elm") || ext(p, "json"), &mut files)
            .map_err(setup("reading project"))?,
    }
    if !files.contains_key("elm.json") {
        return Err(OracleError::Setup(format!("{} has no elm.json", dir.display())));
    }
    for (path, bytes) in files.iter_mut() {
        if !path.ends_with(".elm") {
            continue;
        }
        if variant.stripped()
            && let Ok(text) = std::str::from_utf8(bytes)
            && let Some(new) = strip_annotations(text)
        {
            *bytes = new.into_bytes();
        }
        if variant.rewritten()
            && only.is_none_or(|o| o == path)
            && let Ok(text) = std::str::from_utf8(bytes)
            && let Some(new) = rewrite_exposing(text)
        {
            *bytes = new.into_bytes();
        }
    }
    Ok(Input { files })
}

fn cache_key(input: &Input, variant: Variant, modules: &[String], extra: &str) -> String {
    let mut h = Sha256::new();
    h.update(RUNNER_VERSION.as_bytes());
    h.update([0]);
    h.update(extra.as_bytes());
    h.update([0]);
    h.update(ELM_0_19_1_SHA256.as_bytes());
    h.update(format!("\0{variant:?}\0").as_bytes());
    for m in modules {
        h.update(m.as_bytes());
        h.update([0]);
    }
    h.update([1]);
    for (path, bytes) in &input.files {
        h.update((path.len() as u64).to_be_bytes());
        h.update(path.as_bytes());
        h.update((bytes.len() as u64).to_be_bytes());
        h.update(bytes);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn read_artifacts(dir: &Path, ext: &str) -> std::io::Result<BTreeMap<String, Vec<u8>>> {
    let mut out = BTreeMap::new();
    if !dir.exists() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == ext) {
            let name = path.file_name().expect("file name").to_string_lossy().into_owned();
            out.insert(name, std::fs::read(&path)?);
        }
    }
    Ok(out)
}

fn load_entry(entry: &Path) -> Result<Outcome, OracleError> {
    let json = std::fs::read(entry.join("outcome.json")).map_err(setup("reading cache entry"))?;
    let mut o: Outcome = serde_json::from_slice(&json).map_err(setup("parsing cache entry"))?;
    o.elmi =
        read_artifacts(&entry.join("artifacts"), "elmi").map_err(setup("reading cached .elmi"))?;
    o.elmo =
        read_artifacts(&entry.join("artifacts"), "elmo").map_err(setup("reading cached .elmo"))?;
    Ok(o)
}

/// Whether an outcome is deterministic and may be cached: success, compile errors, or a
/// project-level report (an import cycle, a bad `elm.json`, an unsolvable dependency set).
/// Timeouts, crashes and unparsable output never reach here: they are failures.
pub fn is_cacheable(o: &Outcome) -> bool {
    match (o.exit, o.report.get("type").and_then(|t| t.as_str())) {
        (0, _) | (1, Some("compile-errors")) => true,
        (1, Some("error")) => {
            let title = o.report.get("title").and_then(|t| t.as_str()).unwrap_or("");
            !ENVIRONMENT_TITLES.contains(&title)
        }
        _ => false,
    }
}

/// Project-level reports that describe the environment (the network, the package cache),
/// not the project: they are failures, never cached.
pub const ENVIRONMENT_TITLES: &[&str] = &[
    "PROBLEM LOADING PACKAGE LIST",
    "PROBLEM DOWNLOADING PACKAGE",
    "CORRUPT CACHE",
    "CORRUPT PACKAGE DATA",
    "PROBLEM SOLVING PACKAGE CONSTRAINTS",
];

/// How one oracle run differs from the default (the shared `ELM_HOME`, the default timeout).
#[derive(Clone, Copy, Debug)]
pub struct RunSpec<'a> {
    /// A private `ELM_HOME` (the corpus stages one per build).
    pub elm_home: Option<&'a Path>,
    /// Extra cache-key material: what the home holds (the solved versions, the snapshot).
    pub key_extra: &'a str,
    /// The time limit.
    pub timeout: Duration,
    /// For a rewriting variant, rewrite only this file (D12's per-module fallback).
    pub rewrite_only: Option<&'a str>,
}

impl Default for RunSpec<'_> {
    fn default() -> Self {
        RunSpec { elm_home: None, key_extra: "", timeout: TIMEOUT, rewrite_only: None }
    }
}

impl Oracle {
    /// Runs elm 0.19.1 on `modules` (paths relative to the project) of the project at `dir`, in
    /// `variant`, returning the cached or fresh outcome.
    pub fn run(
        &self,
        dir: &Path,
        variant: Variant,
        modules: &[String],
    ) -> Result<Outcome, OracleError> {
        self.run_with(dir, variant, modules, &RunSpec::default())
    }

    /// [`Oracle::run`], under `spec`.
    pub fn run_with(
        &self,
        dir: &Path,
        variant: Variant,
        modules: &[String],
        spec: &RunSpec<'_>,
    ) -> Result<Outcome, OracleError> {
        let elm = self.runnable_binary()?;
        let elm_home = match spec.elm_home {
            Some(h) => h.to_path_buf(),
            None => self.ensure_elm_home()?,
        };
        let input = read_project_only(dir, variant, spec.rewrite_only)?;
        let entry = self.entry(&input, variant, modules, spec.key_extra);
        let root = &self.root;
        if entry.join("outcome.json").exists() {
            let mut o = load_entry(&entry)?;
            o.cached = true;
            return Ok(o);
        }

        // Fresh copy of exactly the hashed bytes, with no elm-stuff.
        let work_root = root.join("work");
        std::fs::create_dir_all(&work_root).map_err(setup("creating work dir"))?;
        let work = stage_path(&work_root.join(entry.file_name().expect("a key")));
        for (path, bytes) in &input.files {
            let p = work.join(path);
            std::fs::create_dir_all(p.parent().expect("parent"))
                .map_err(setup("copying project"))?;
            std::fs::write(&p, bytes).map_err(setup("copying project"))?;
        }
        assert!(!work.join("elm-stuff").exists(), "fresh copy must not contain elm-stuff");

        let result = invoke(&elm, &elm_home, &work, modules, spec.timeout);
        let outcome = match result {
            Ok(o) => o,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&work);
                return Err(e);
            }
        };
        if !is_cacheable(&outcome) {
            let _ = std::fs::remove_dir_all(&work);
            return Err(OracleError::Failure(format!(
                "exit {} with report {}",
                outcome.exit, outcome.report
            )));
        }

        // Stage the entry beside its destination, then publish.
        std::fs::create_dir_all(entry.parent().expect("parent"))
            .map_err(setup("creating cache dir"))?;
        let staged = stage_path(&entry);
        let artifacts = staged.join("artifacts");
        std::fs::create_dir_all(&artifacts).map_err(setup("staging cache entry"))?;
        for (name, bytes) in outcome.elmi.iter().chain(&outcome.elmo) {
            std::fs::write(artifacts.join(name), bytes).map_err(setup("staging cache entry"))?;
        }
        let json = serde_json::to_vec_pretty(&outcome).map_err(setup("serializing outcome"))?;
        std::fs::write(staged.join("outcome.json"), json).map_err(setup("staging cache entry"))?;
        if self.fail_before_publish {
            let _ = std::fs::remove_dir_all(&work);
            return Err(OracleError::Setup("test hook: interrupted before publishing".into()));
        }
        publish(&staged, &entry)?;
        let _ = std::fs::remove_dir_all(&work);
        load_entry(&entry)
    }

    /// The cache entry of a run: `oracle/<binary>/<key>` under the root.
    fn entry(
        &self,
        input: &Input,
        variant: Variant,
        modules: &[String],
        key_extra: &str,
    ) -> PathBuf {
        let key = cache_key(input, variant, modules, key_extra);
        self.root.join("oracle").join(&ELM_0_19_1_SHA256[..12]).join(&key[..12])
    }

    /// The oracle binary, once `unshare -rn` is known to work (the oracle must run offline).
    fn runnable_binary(&self) -> Result<PathBuf, OracleError> {
        let elm = self.ensure_binary()?;
        if !self.unshare_checked() {
            return Err(OracleError::Setup(
                "`unshare -rn` does not work here (user namespaces disabled?); the oracle must run offline".into(),
            ));
        }
        Ok(elm)
    }

    /// The cached outcome of a run, if there is one: no Elm, no staging.
    pub fn cached(
        &self,
        dir: &Path,
        variant: Variant,
        modules: &[String],
        key_extra: &str,
    ) -> Result<Option<Outcome>, OracleError> {
        self.cached_only(dir, variant, modules, key_extra, None)
    }

    /// The cache key of the build of `variant` over the project's current bytes.
    pub fn input_key(
        &self,
        dir: &Path,
        variant: Variant,
        modules: &[String],
        key_extra: &str,
    ) -> Result<String, OracleError> {
        let input = read_project_only(dir, variant, None)?;
        Ok(cache_key(&input, variant, modules, key_extra))
    }

    /// [`Oracle::cached`] for a build rewriting only `only` ([`RunSpec::rewrite_only`]).
    pub fn cached_only(
        &self,
        dir: &Path,
        variant: Variant,
        modules: &[String],
        key_extra: &str,
        only: Option<&str>,
    ) -> Result<Option<Outcome>, OracleError> {
        let input = read_project_only(dir, variant, only)?;
        let entry = self.entry(&input, variant, modules, key_extra);
        if !entry.join("outcome.json").exists() {
            return Ok(None);
        }
        let mut o = load_entry(&entry)?;
        o.cached = true;
        Ok(Some(o))
    }

    /// Runs elm 0.19.1 on `modules` of the project at `dir` *in place* (no copy, no cache),
    /// with the shared `ELM_HOME`. For large generated projects whose results the caller
    /// stores itself (the Unicode differential).
    pub fn run_in_place(
        &self,
        dir: &Path,
        modules: &[String],
        timeout: Duration,
    ) -> Result<Outcome, OracleError> {
        self.runnable_binary()?;
        let elm_home = self.ensure_elm_home()?;
        let _ = std::fs::remove_dir_all(dir.join("elm-stuff"));
        let out = self.timed_in_place(dir, &elm_home, modules, timeout).map(|(_, o)| o);
        let _ = std::fs::remove_dir_all(dir.join("elm-stuff"));
        out
    }

    /// Runs elm 0.19.1 on `modules` of `work` in place with `elm_home`, keeping `elm-stuff`
    /// (so a second run is a rebuild), and returns its wall time. Not cached: for the phase
    /// profile.
    pub fn timed_in_place(
        &self,
        work: &Path,
        elm_home: &Path,
        modules: &[String],
        timeout: Duration,
    ) -> Result<(Duration, Outcome), OracleError> {
        let elm = self.runnable_binary()?;
        let started = Instant::now();
        let out = invoke(&elm, elm_home, work, modules, timeout)?;
        Ok((started.elapsed(), out))
    }
}

fn invoke(
    elm: &Path,
    elm_home: &Path,
    work: &Path,
    modules: &[String],
    timeout: Duration,
) -> Result<Outcome, OracleError> {
    // At the lowest CPU priority: this is a desktop, and corpus runs are long.
    let mut child = Command::new("nice")
        .args(["-n", "19", "unshare", "-rn"])
        .arg(elm)
        .arg("make")
        .args(modules)
        .args(["--output=/dev/null", "--report=json"])
        .env("ELM_HOME", elm_home)
        .current_dir(work)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| OracleError::Failure(format!("spawning elm: {e}")))?;
    let mut stdout = child.stdout.take().expect("piped");
    let mut stderr = child.stderr.take().expect("piped");
    let out_t = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = stdout.read_to_end(&mut v);
        v
    });
    let err_t = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = stderr.read_to_end(&mut v);
        v
    });
    let started = Instant::now();
    let status = loop {
        if let Some(s) =
            child.try_wait().map_err(|e| OracleError::Failure(format!("waiting for elm: {e}")))?
        {
            break s;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(OracleError::Failure(format!("timeout after {}s", timeout.as_secs())));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _stdout = out_t.join().unwrap_or_default();
    let stderr = err_t.join().unwrap_or_default();
    let Some(exit) = status.code() else {
        return Err(OracleError::Failure("elm was killed by a signal".into()));
    };
    let report = if exit == 0 {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&escape_raw_controls(&stderr)).map_err(|_| {
            OracleError::Failure(format!(
                "exit {exit} with non-JSON output: {}",
                String::from_utf8_lossy(&stderr)
            ))
        })?
    };
    let stuff = work.join("elm-stuff/0.19.1");
    Ok(Outcome {
        exit,
        report,
        cached: false,
        elmi: read_artifacts(&stuff, "elmi")
            .map_err(|e| OracleError::Failure(format!("reading .elmi: {e}")))?,
        elmo: read_artifacts(&stuff, "elmo")
            .map_err(|e| OracleError::Failure(format!("reading .elmo: {e}")))?,
    })
}

/// The oracle's judgement of one module.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OracleVerdict {
    /// Compiled: an `.elmi` was produced and no problem was reported for it.
    Accept,
    /// Rejected in `phase`; the first problem's region as `((line, col), (line, col))`.
    Reject(nuni_base::Phase, ((u32, u32), (u32, u32))),
    /// Neither reported nor compiled: a transitive import failed.
    Blocked,
    /// The build failed with an import cycle (Elm reports it for the whole project).
    ProjectError,
    /// Not comparable, with the reason (e.g. `unmapped-title: …`).
    Excluded(String),
}

/// Escapes raw control bytes inside JSON strings. elm 0.19.1 writes source excerpts into its
/// `--report=json` messages without escaping tabs and other control characters, which strict
/// JSON forbids; outside strings the bytes are left alone.
pub fn escape_raw_controls(json: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(json.len());
    let (mut in_string, mut escaped) = (false, false);
    for &b in json {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            } else if b < 0x20 {
                out.extend_from_slice(format!("\\u{b:04x}").as_bytes());
                continue;
            }
        } else if b == b'"' {
            in_string = true;
        }
        out.push(b);
    }
    out
}

/// The module names in an `IMPORT CYCLE` report: the yellow styled chunks of its message.
pub fn cycle_members(report: &serde_json::Value) -> Vec<String> {
    report
        .get("message")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter(|chunk| chunk.get("color").and_then(|c| c.as_str()) == Some("yellow"))
        .filter_map(|chunk| chunk.get("string").and_then(|s| s.as_str()).map(str::to_owned))
        .collect()
}

/// The `.elmi` file name Elm writes for a module (`Foo.Bar` → `Foo-Bar.elmi`).
pub fn elmi_name(module: &str) -> String {
    format!("{}.elmi", module.replace('.', "-"))
}

/// Per-module verdicts from one invocation that listed every module (verdict method (b),
/// milestone 1 checkpoint 4): a module with an entry in the error report is rejected in the
/// phase of its first problem; otherwise a produced `.elmi` means accepted; otherwise the
/// module was blocked by a failed import. A cycle report makes the modules Elm names in the
/// cycle `ProjectError` and every other module `Excluded("build-failed")`.
pub fn module_verdicts(outcome: &Outcome, modules: &[String]) -> Vec<(String, OracleVerdict)> {
    if outcome.report.get("type").and_then(|t| t.as_str()) == Some("error") {
        // Elm fails the whole build. For a cycle it names one; its members are the
        // highlighted (yellow) module names in the message box, and every other module is not
        // comparable. Any other project-level report excludes every module.
        let title = outcome.report.get("title").and_then(|t| t.as_str()).unwrap_or("");
        if title != "IMPORT CYCLE" {
            return modules
                .iter()
                .map(|m| (m.clone(), OracleVerdict::Excluded(format!("project-error: {title}"))))
                .collect();
        }
        let members = cycle_members(&outcome.report);
        return modules
            .iter()
            .map(|m| {
                let v = if members.contains(m) {
                    OracleVerdict::ProjectError
                } else {
                    OracleVerdict::Excluded("build-failed".into())
                };
                (m.clone(), v)
            })
            .collect();
    }
    let errors =
        outcome.report.get("errors").and_then(|e| e.as_array()).cloned().unwrap_or_default();
    modules
        .iter()
        .map(|m| {
            let entry =
                errors.iter().find(|e| e.get("name").and_then(|n| n.as_str()) == Some(m.as_str()));
            let verdict = match entry
                .and_then(|e| e.get("problems"))
                .and_then(|p| p.as_array())
                .and_then(|p| p.first())
            {
                Some(problem) => {
                    let title = problem.get("title").and_then(|t| t.as_str()).unwrap_or("");
                    let text = crate::phase::message_text(
                        problem.get("message").unwrap_or(&serde_json::Value::Null),
                    );
                    let pos = |k: &str| {
                        let p = &problem["region"][k];
                        (
                            p["line"].as_u64().unwrap_or(0) as u32,
                            p["column"].as_u64().unwrap_or(0) as u32,
                        )
                    };
                    match crate::phase::phase_of(title, &text) {
                        Some(phase) => OracleVerdict::Reject(phase, (pos("start"), pos("end"))),
                        None => OracleVerdict::Excluded(format!("unmapped-title: {title}")),
                    }
                }
                None if entry.is_some() => {
                    OracleVerdict::Excluded("error entry without problems".into())
                }
                None if outcome.elmi.contains_key(&elmi_name(m)) => OracleVerdict::Accept,
                None => OracleVerdict::Blocked,
            };
            (m.clone(), verdict)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishing_over_an_existing_entry_is_success_and_cleans_up() {
        let root = std::env::temp_dir().join(format!("nuni-publish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dest = root.join("entry");
        std::fs::create_dir_all(dest.join("artifacts")).unwrap();
        std::fs::write(dest.join("outcome.json"), b"first").unwrap();
        let staged = stage_path(&dest);
        std::fs::create_dir_all(staged.join("artifacts")).unwrap();
        std::fs::write(staged.join("outcome.json"), b"second").unwrap();
        publish(&staged, &dest).expect("an existing destination is success");
        assert!(!staged.exists(), "the losing stage is removed");
        assert_eq!(std::fs::read(dest.join("outcome.json")).unwrap(), b"first");
        // A destination that cannot be created is an error.
        let bad = root.join("missing-parent/entry");
        let staged = stage_path(&root.join("other"));
        std::fs::create_dir_all(&staged).unwrap();
        assert!(publish(&staged, &bad).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rewrites_multiline_exposing_lists() {
        let src = "module Main exposing\n    ( a\n    , b\n    )\n\na = 1\n";
        // Whitespace before the list is kept: `exposing\n    (..)` is valid Elm.
        assert_eq!(rewrite_exposing(src).unwrap(), "module Main exposing\n    (..)\n\na = 1\n");
        let port = "-- comment\nport module P exposing (x)\nx = 1\n";
        assert_eq!(
            rewrite_exposing(port).unwrap(),
            "-- comment\nport module P exposing (..)\nx = 1\n"
        );
        assert_eq!(rewrite_exposing("x = 1\n"), None);
        // Nested parentheses in the list: `exposing (Maybe(..), f)`.
        assert_eq!(
            rewrite_exposing("module M exposing (T(..), f)\n").unwrap(),
            "module M exposing (..)\n"
        );
    }

    fn outcome(report: serde_json::Value, elmi: &[&str]) -> Outcome {
        Outcome {
            exit: 1,
            report,
            elmi: elmi.iter().map(|n| ((*n).to_owned(), Vec::new())).collect(),
            elmo: BTreeMap::new(),
            cached: false,
        }
    }

    #[test]
    fn unmapped_titles_become_excluded_records() {
        let report = serde_json::json!({"type": "compile-errors", "errors": [
            {"path": "src/A.elm", "name": "A", "problems": [
                {"title": "A TITLE ELM NEVER WROTE", "region": {"start": {"line": 1, "column": 1}, "end": {"line": 1, "column": 2}}, "message": ["?"]}
            ]},
            {"path": "src/B.elm", "name": "B", "problems": [
                {"title": "NAMING ERROR", "region": {"start": {"line": 3, "column": 5}, "end": {"line": 3, "column": 6}}, "message": ["x"]}
            ]}
        ]});
        let v = module_verdicts(
            &outcome(report, &["C.elmi"]),
            &["A".into(), "B".into(), "C".into(), "D".into()],
        );
        assert!(
            matches!(&v[0].1, OracleVerdict::Excluded(r) if r.starts_with("unmapped-title")),
            "{v:?}"
        );
        assert_eq!(v[1].1, OracleVerdict::Reject(nuni_base::Phase::Names, ((3, 5), (3, 6))));
        assert_eq!(v[2].1, OracleVerdict::Accept);
        assert_eq!(v[3].1, OracleVerdict::Blocked);
    }

    #[test]
    fn a_cycle_names_its_members_and_excludes_the_rest() {
        let report = serde_json::json!({"type": "error", "title": "IMPORT CYCLE", "path": null, "message": [
            "Your module imports form a cycle:\n    ",
            {"bold": false, "color": "yellow", "string": "Y", "underline": false},
            "\n    ",
            {"bold": false, "color": "yellow", "string": "X", "underline": false},
            "\n\nLearn more"
        ]});
        let v = module_verdicts(&outcome(report, &[]), &["X".into(), "Y".into(), "Z".into()]);
        assert_eq!(v[0].1, OracleVerdict::ProjectError);
        assert_eq!(v[1].1, OracleVerdict::ProjectError);
        assert_eq!(v[2].1, OracleVerdict::Excluded("build-failed".into()));
    }

    #[test]
    fn raw_tabs_in_report_strings_are_escaped() {
        let raw = b"{\"message\": [\"5| {- a\ttab -}\"],\n \"x\": \"a\\\"\tb\"}";
        let v: serde_json::Value = serde_json::from_slice(&escape_raw_controls(raw)).unwrap();
        assert_eq!(v["message"][0], "5| {- a\ttab -}");
        assert_eq!(v["x"], "a\"\tb");
        assert!(
            serde_json::from_slice::<serde_json::Value>(raw).is_err(),
            "the raw form is invalid JSON"
        );
    }

    #[test]
    fn cacheable_outcomes_are_verdicts_and_project_reports() {
        let o = |exit: i32, report: serde_json::Value| Outcome { exit, ..outcome(report, &[]) };
        assert!(is_cacheable(&o(0, serde_json::Value::Null)));
        assert!(is_cacheable(&o(1, serde_json::json!({"type": "compile-errors", "errors": []}))));
        assert!(is_cacheable(&o(1, serde_json::json!({"type": "error", "title": "IMPORT CYCLE"}))));
        assert!(!is_cacheable(&o(
            1,
            serde_json::json!({"type": "error", "title": "PROBLEM LOADING PACKAGE LIST"})
        )));
        assert!(is_cacheable(&o(1, serde_json::json!({"type": "error", "title": "BAD JSON"}))));
        assert!(!is_cacheable(&o(1, serde_json::Value::Null)));
        assert!(!is_cacheable(&o(2, serde_json::json!({"type": "compile-errors"}))));
    }

    #[test]
    fn inputs_are_elm_json_and_source_directories_with_kernel_js() {
        let dir = std::env::temp_dir().join(format!("nuni-inputs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/Elm/Kernel")).unwrap();
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::write(dir.join("elm.json"), br#"{"type":"package"}"#).unwrap();
        std::fs::write(dir.join("src/A.elm"), b"a").unwrap();
        std::fs::write(dir.join("src/Elm/Kernel/A.js"), b"js").unwrap();
        std::fs::write(dir.join("tests/T.elm"), b"t").unwrap();
        std::os::unix::fs::symlink("/etc", dir.join("src/escape")).unwrap();
        let files: Vec<String> =
            read_project(&dir, Variant::Pristine).unwrap().files.into_keys().collect();
        assert_eq!(files, ["elm.json", "src/A.elm", "src/Elm/Kernel/A.js"]);
        std::fs::write(
            dir.join("elm.json"),
            br#"{"type":"application","source-directories":["../outside"]}"#,
        )
        .unwrap();
        assert!(read_project(&dir, Variant::Pristine).is_err(), "an escaping source directory");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_changes_with_invocation_variant_and_bytes() {
        let mut files = BTreeMap::new();
        files.insert("elm.json".to_owned(), b"{}".to_vec());
        files.insert("src/Main.elm".to_owned(), b"module Main exposing (..)\n".to_vec());
        let input = Input { files };
        let base = cache_key(&input, Variant::Pristine, &["src/Main.elm".into()], "");
        assert_ne!(base, cache_key(&input, Variant::RewriteExposing, &["src/Main.elm".into()], ""));
        assert_ne!(
            base,
            cache_key(&input, Variant::Pristine, &["src/Main.elm".into(), "src/B.elm".into()], "")
        );
        let mut changed = input.files.clone();
        changed.insert("src/Main.elm".to_owned(), b"module Main exposing (x)\n".to_vec());
        assert_ne!(
            base,
            cache_key(&Input { files: changed }, Variant::Pristine, &["src/Main.elm".into()], "")
        );
        assert_eq!(base, cache_key(&input, Variant::Pristine, &["src/Main.elm".into()], ""));
        // The extra key (what a private home holds) is part of the address.
        assert_ne!(base, cache_key(&input, Variant::Pristine, &["src/Main.elm".into()], "deps"));
    }
}

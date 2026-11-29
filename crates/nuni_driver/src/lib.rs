//! The driver: a pure function from an in-memory [`Project`] to per-module results.
//!
//! It touches no filesystem, network or `elm.json` (that is `nuni_elm_project`'s job). The
//! pipeline (architecture: Concurrency model):
//!
//! 1. **Phase 1** (parallel): lex and parse every file, interning names into file-local
//!    tables.
//! 2. **Phase 2** (serial): merge the local tables into the session interner in sorted
//!    (package, module) order, so symbol IDs are deterministic; check headers; resolve every
//!    import against its package's scope ([`imports`]); keep the modules reachable from the
//!    root; find import cycles.
//! 3. **Phase 3** (parallel): analyze each module once its imports have finished, under
//!    `catch_unwind`: a panic becomes an `Internal` verdict, and the pool always drains.
//!
//! Results are sorted by module and each module's diagnostics by (span, phase, code,
//! message), so output never depends on scheduling (I8).

mod imports;
mod schedule;

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use nuni_base::{
    DiagKind, Diagnostic, FileId, Interner, LineIndex, LocalInterner, ModuleId, Phase, Span, codes,
};
use nuni_ir::{Interface, TypeTable, TypedIr};
use nuni_syntax::{SourceText, SyntaxKind, SyntaxTree};

use imports::{Import, Target};

/// One module's source.
#[derive(Clone, Debug)]
pub struct ModuleSource {
    /// The dotted module name its path implies (`src/A/B.elm` is `A.B`). Ignored for a
    /// standalone file, which is named after its header.
    pub name: String,
    /// The file's bytes.
    pub bytes: Vec<u8>,
    /// Whether the file was found in a source directory, as every module of a project is.
    /// Such a module must have a `module` header naming it. A file checked on its own
    /// (`nuni dump`) need not: Elm 0.19.1 accepts a headerless file outside the source
    /// directories as `Main` (`builder/src/Build.hs`: `LInside` modules go through
    /// `crawlModule`, which rejects a missing name; `LOutside` roots do not).
    pub in_source_dir: bool,
}

/// A package (or the root application) and its modules.
#[derive(Clone, Debug, Default)]
pub struct Package {
    /// `author/project`, or the application's name.
    pub name: String,
    /// Indices of the packages it depends on directly.
    pub direct_deps: Vec<usize>,
    /// Modules it exposes to its dependents.
    pub exposed: Vec<String>,
    /// Modules for which a kernel `.js` file exists (`Elm.Kernel.*` imports).
    pub kernel_modules: Vec<String>,
    /// Its modules.
    pub modules: Vec<ModuleSource>,
}

/// Everything to check.
#[derive(Clone, Debug, Default)]
pub struct Project {
    /// All packages; the root is one of them.
    pub packages: Vec<Package>,
    /// The index of the root application or package.
    pub root: usize,
}

/// What to keep after a module is analyzed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Retain {
    /// Only interfaces and diagnostics (`check`; bounds memory).
    InterfacesOnly,
    /// Also the typed IR (`dump`, the parity harness).
    TypedIr,
}

/// The last phase analysis runs for modules outside the root package (plan M3-D1, M4-D4):
/// dependencies are type-checked, so a nuni bug in one shows. A dependency module with errors
/// is trusted (Elm built it): its importers are still checked.
pub const DEPENDENCY_CEILING: Phase = Phase::Types;

/// Options for [`check`].
#[derive(Clone, Debug)]
pub struct Options {
    /// Worker threads for phases 1 and 3 (0 is taken as 1).
    pub threads: usize,
    /// What to keep.
    pub retain: Retain,
    /// The I12 test mode: a seeded interner (see `nuni_base::Interner::with_seed`).
    pub interner_seed: Option<u64>,
    /// The last phase to run: verdicts use the diagnostics of the phases up to it. Modules
    /// outside the root package stop at [`DEPENDENCY_CEILING`] if it comes first.
    pub through: Phase,
    /// Faults injected into analysis, for the driver's robustness tests.
    #[doc(hidden)]
    pub inject: Inject,
}

/// Faults the robustness tests inject into phase 3, by module name.
#[doc(hidden)]
#[derive(Clone, Debug, Default)]
pub struct Inject {
    /// Analysis of these modules panics.
    pub panic: Vec<String>,
    /// Analysis of these modules ends in a work limit.
    pub limit: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            threads: 1,
            retain: Retain::InterfacesOnly,
            interner_seed: None,
            through: Phase::Main,
            inject: Inject::default(),
        }
    }
}

/// A module's verdict.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// No errors.
    Accept,
    /// Rejected; the phase that decides it (see [`verdict`]).
    Reject(Phase),
    /// An import did not finish `Accept`, or a dependency's module shadows this one.
    Blocked,
    /// A member of an import cycle.
    ProjectError,
    /// A resource limit fired.
    Limit,
    /// A caught panic: always a nuni bug.
    Internal,
}

/// One module's result.
#[derive(Debug)]
pub struct ModuleOutcome {
    /// The package index.
    pub package: usize,
    /// The module name.
    pub name: String,
    /// Its index in [`ProjectResult::modules`] and [`ProjectResult::interfaces`].
    pub id: ModuleId,
    /// The file ID its spans use.
    pub file: FileId,
    /// The verdict.
    pub verdict: Verdict,
    /// Diagnostics, sorted.
    pub diagnostics: Vec<Diagnostic>,
    /// The modules its imports resolve to, without repeats, in import order (default
    /// imports first). Kernel modules and failed imports are not listed.
    pub imports: Vec<ModuleId>,
    /// The typed IR, with [`Retain::TypedIr`], if the module was analyzed.
    pub typed: Option<TypedIr>,
    /// The source text (for spans and the line index).
    pub source: SourceText,
    /// The line index.
    pub line_index: LineIndex,
    /// The tree, with [`Retain::TypedIr`] (`dump cst`).
    pub tree: Option<SyntaxTree>,
    /// For a root module a direct dependency's module of the same name shadows: that
    /// dependency's package index. Elm never reads this file (`Build.hs:276-278`), so the
    /// verdict is [`Verdict::Blocked`] with no diagnostic; importing the name is ambiguous.
    pub shadowed_by: Option<usize>,
    /// A dependency module read only through syntax-broken modules (so that their other
    /// declarations could be checked): Elm never reads it, so records and the CLI leave it out.
    pub hidden: bool,
}

/// The result of [`check`].
#[derive(Debug)]
pub struct ProjectResult {
    /// Every analyzed module (the root package's, and the dependency modules they reach),
    /// sorted by (package name, module name).
    pub modules: Vec<ModuleOutcome>,
    /// Per [`ModuleId`]: the module's interface (empty for a module that was not analyzed),
    /// which names it ([`Interface::canonical`]).
    pub interfaces: Vec<Arc<Interface>>,
    /// The session interner, for resolving symbols in outputs.
    pub interner: Interner,
    /// Where the time went, phase by phase (plan M6, timing trace): the only field that
    /// differs between runs (I8 covers the rest).
    pub timings: Vec<PhaseTime>,
}

/// One phase of a [`check`]: `parse` (phase 1, with discovery), `resolve` (phase 2),
/// `analyze` (phase 3) or `finish` (the results).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhaseTime {
    /// The phase.
    pub name: &'static str,
    /// Its elapsed time.
    pub wall: Duration,
    /// The time workers spent in its jobs, summed.
    pub busy: Duration,
    /// How many workers ran its jobs (at most, for a phase run in rounds).
    pub threads: u32,
}

/// Busy time and workers, as jobs report them.
#[derive(Default)]
pub(crate) struct Meter {
    busy_ns: AtomicU64,
    threads: AtomicU32,
}

impl Meter {
    /// Runs one job, counting its time.
    pub(crate) fn job<R>(&self, f: impl FnOnce() -> R) -> R {
        let t = Instant::now();
        let r = f();
        self.busy_ns.fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
        r
    }

    /// Records that `n` workers ran.
    pub(crate) fn workers(&self, n: usize) {
        self.threads.fetch_max(n as u32, Ordering::Relaxed);
    }

    /// A phase that runs on the calling thread: busy for all of it, on one thread (as the CLI
    /// reports its own).
    fn serial(name: &'static str, wall: Duration) -> PhaseTime {
        PhaseTime { name, wall, busy: wall, threads: 1 }
    }

    fn phase(&self, name: &'static str, wall: Duration) -> PhaseTime {
        PhaseTime {
            name,
            wall,
            busy: Duration::from_nanos(self.busy_ns.load(Ordering::Relaxed)),
            threads: self.threads.load(Ordering::Relaxed),
        }
    }
}

/// The verdict for a module's own diagnostics, by the architecture plan's precedence
/// (Interfaces, `nuni_driver`): own syntax errors, then import errors, then internal errors,
/// then limits, then the earliest phase with an error, then accept. Cycles and blocking come
/// from the import graph.
pub fn verdict(diags: &[Diagnostic]) -> Verdict {
    let errors = || diags.iter().filter(|d| d.kind == DiagKind::Error);
    if errors().any(|d| d.phase == Phase::Syntax) {
        return Verdict::Reject(Phase::Syntax);
    }
    if errors().any(|d| d.phase == Phase::Imports) {
        return Verdict::Reject(Phase::Imports);
    }
    if diags.iter().any(|d| d.kind == DiagKind::Internal) {
        return Verdict::Internal;
    }
    if diags.iter().any(|d| d.kind == DiagKind::Limit) {
        return Verdict::Limit;
    }
    match errors().map(|d| d.phase).min() {
        Some(p) => Verdict::Reject(p),
        None => Verdict::Accept,
    }
}

/// What the parser must know about a package, from its name (`Elm/Package.hs:83`): a name
/// with a `/` is a package, and its author `elm` or `elm-explorations` makes it a kernel
/// package. Applications are named without a `/`.
pub fn parse_options(package_name: &str) -> nuni_syntax::ParseOptions {
    let author = package_name.split_once('/').map(|(a, _)| a);
    nuni_syntax::ParseOptions {
        package: author.is_some(),
        kernel: matches!(author, Some("elm" | "elm-explorations")),
    }
}

/// One file through Syntax only (`nuni dump tokens|cst`).
#[derive(Debug)]
pub struct ParsedFile {
    /// The module name its header gives, or `Main`.
    pub name: String,
    /// The source text.
    pub source: SourceText,
    /// The tree.
    pub tree: SyntaxTree,
    /// Its syntax diagnostics, sorted.
    pub diagnostics: Vec<Diagnostic>,
    /// The line index.
    pub line_index: LineIndex,
}

/// Lexes and parses one standalone file of an application, as `check` does (as file 0).
pub fn parse_file(bytes: Vec<u8>) -> ParsedFile {
    nuni_base::on_big_stack(|| {
        let file = FileId(0);
        let (source, mut diagnostics) = source_text(bytes, file);
        let (mut tree, _) =
            nuni_syntax::parse(nuni_syntax::lex(&source, file), file, parse_options("app"));
        diagnostics.append(&mut tree.diagnostics);
        diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let name = header_name(&tree, source.bytes(), file).map_or("Main".to_owned(), |(n, _)| n);
        let line_index = LineIndex::new(source.bytes(), &tree.tokens.cr_ranges);
        ParsedFile { name, source, tree, diagnostics, line_index }
    })
}

/// The source text of a file; a file that is too large gets an empty text and a Limit.
fn source_text(bytes: Vec<u8>, file: FileId) -> (SourceText, Vec<Diagnostic>) {
    match SourceText::new(bytes) {
        Ok(s) => (s, Vec::new()),
        Err(e) => (
            SourceText::new(Vec::new()).expect("empty input"),
            vec![Diagnostic::limit(
                Phase::Syntax,
                codes::FILE_TOO_LARGE,
                Span::new(file, 0, 0),
                e.to_string(),
            )],
        ),
    }
}

/// The module name written in a header, if any, with its span.
fn header_name(tree: &SyntaxTree, src: &[u8], file: FileId) -> Option<(String, Span)> {
    let header = tree
        .children(tree.root())
        .into_iter()
        .find(|&c| tree.node(c).kind == SyntaxKind::ModuleHeader)?;
    module_name(tree, header, src, file)
}

/// The text and span of the `ModuleName` child of a header or an import.
fn module_name(
    tree: &SyntaxTree,
    parent: nuni_syntax::NodeId,
    src: &[u8],
    file: FileId,
) -> Option<(String, Span)> {
    let name =
        tree.children(parent).into_iter().find(|&c| tree.node(c).kind == SyntaxKind::ModuleName)?;
    let tok = tree.first_significant(name)?;
    let (s, e) = tree.tokens.range(tok);
    Some((
        String::from_utf8_lossy(&src[s as usize..e as usize]).into_owned(),
        Span::new(file, s, e),
    ))
}

/// A module's imports: its package's default imports (when elm/core is in its scope), then
/// its own, in source order.
fn imports_of(
    tree: &SyntaxTree,
    src: &[u8],
    file: FileId,
    project: &Project,
    package: usize,
) -> Vec<Import> {
    let mut out: Vec<Import> = defaults_of(project, package)
        .iter()
        .map(|d| Import { name: d.module.to_owned(), span: Span::new(file, 0, 0) })
        .collect();
    for c in tree.children(tree.root()) {
        if tree.node(c).kind == SyntaxKind::Import
            && let Some((name, span)) = module_name(tree, c, src, file)
        {
            // Elm reports every problem of a name at its written import (`Build.hs:508-526`,
            // `regionDict`), the default import's included.
            for d in out.iter_mut().filter(|d| d.name == name && d.span.start == d.span.end) {
                d.span = span;
            }
            out.push(Import { name, span });
        }
    }
    out
}

/// Source bytes per parsing worker. Starting a thread costs about as much as lexing and parsing
/// 10 KiB; this keeps the dozen small modules of elm/core's default imports on one thread
/// (W1 with 24 threads, a worker per module: +7.7%, M3 CP3).
const BYTES_PER_WORKER: usize = 256 << 10;

/// A package's default imports. Elm requires elm/core in every project; a project built
/// without it (an in-memory test project) gets none rather than eleven failures.
fn defaults_of(project: &Project, package: usize) -> &'static [nuni_canon::ImportSpec] {
    let pkg = &project.packages[package];
    let has_core = pkg.direct_deps.iter().any(|&d| project.packages[d].name == "elm/core");
    if has_core { nuni_canon::default_imports(&pkg.name) } else { &[] }
}

/// Runs `f` on every index in `0..n` over at most `workers` threads with 64 MiB stacks, and
/// returns the results in index order. Inline when one worker suffices.
fn parallel_map<R: Send>(workers: usize, n: usize, f: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let workers = workers.clamp(1, n.max(1));
    if workers == 1 {
        return (0..n).map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let parts: Vec<Vec<(usize, R)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(nuni_base::STACK_SIZE)
                    .spawn_scoped(s, || {
                        let mut out = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            if i >= n {
                                break out;
                            }
                            out.push((i, f(i)));
                        }
                    })
                    .expect("spawning a worker")
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    let mut out: Vec<Option<R>> = (0..n).map(|_| None).collect();
    for (i, r) in parts.into_iter().flatten() {
        out[i] = Some(r);
    }
    out.into_iter().map(|r| r.expect("every index ran")).collect()
}

/// An empty interface, for a module that was not analyzed (or whose analysis panicked).
fn empty_interface(module: ModuleId, canonical: nuni_ir::ModuleName) -> Arc<Interface> {
    Arc::new(Interface {
        module,
        canonical,
        values: Vec::new(),
        ctors: Vec::new(),
        unions: Vec::new(),
        aliases: Vec::new(),
        binops: Vec::new(),
        by_name: Vec::new(),
        types: Arc::new(TypeTable::default()),
        quants: Vec::new(),
    })
}

/// A module after phase 1.
struct Parsed<'s> {
    tree: SyntaxTree,
    local: LocalInterner<'s>,
    diagnostics: Vec<Diagnostic>,
    name: String,
    imports: Vec<Import>,
    /// No syntax errors.
    ok: bool,
    /// Its header and imports parsed (`SyntaxTree::analyzable`): with syntax errors elsewhere,
    /// its imports are resolved and its other declarations analyzed (plan M5, recovery).
    analyzable: bool,
}

/// A [`Parsed`] module after the phase-2 merge, without its local table.
struct Read {
    /// Its index among the modules read.
    slot: usize,
    tree: SyntaxTree,
    diagnostics: Vec<Diagnostic>,
    name: String,
    ok: bool,
    analyzable: bool,
}

/// A module after phase 2.
struct Slot {
    package: usize,
    name: String,
    canonical: nuni_ir::ModuleName,
    file: FileId,
    source: SourceText,
    tree: SyntaxTree,
    diagnostics: Vec<Diagnostic>,
    /// Its resolved imports, without repeats.
    imports: Vec<ModuleId>,
    /// Per import, in order (the default ones first): the module, or `None` for a kernel
    /// module or a failed import.
    targets: Vec<Option<ModuleId>>,
    /// Its default imports.
    defaults: &'static [nuni_canon::ImportSpec],
    /// Whether its package is a kernel package.
    kernel: bool,
    /// A verdict decided in phase 2 (syntax or import errors, a cycle, shadowing).
    decided: Option<Verdict>,
    /// Syntax-broken with its header and imports parsed and resolved: analyzed, for its
    /// diagnostics, once every import finished `Accept` (plan M5, recovery).
    recover: bool,
    /// Read only through syntax-broken modules: Elm never reads it (`ModuleOutcome::hidden`).
    hidden: bool,
    /// The dependency package exposing a module of this name, which Elm reads instead.
    shadowed_by: Option<usize>,
    /// The last phase its analysis runs.
    through: Phase,
    /// A dependency's module: Elm built its package, so its own Types errors do not decide its
    /// verdict (they are nuni's to explain: a nuni bug, or an Elm accident Elm accepts and the
    /// ledger records). They stay among its diagnostics.
    trusted: bool,
}

/// Phase 1 for one module: its source, tree, header checks and imports.
fn parse_one<'s>(
    project: &Project,
    order: &[(usize, usize)],
    sources: &'s [OnceLock<SourceText>],
    i: usize,
) -> Parsed<'s> {
    let (p, m) = order[i];
    let file = FileId(i as u32);
    let module = &project.packages[p].modules[m];
    let (text, mut diags) = source_text(module.bytes.clone(), file);
    let source = sources[i].get_or_init(|| text);
    let opts = parse_options(&project.packages[p].name);
    let (mut tree, local) = nuni_syntax::parse(nuni_syntax::lex(source, file), file, opts);
    diags.append(&mut tree.diagnostics);
    // Headers: a module of a source directory is named by its path and must say so; a
    // standalone file is named by its header.
    let name = match (header_name(&tree, source.bytes(), file), module.in_source_dir) {
        (None, true) => {
            diags.push(Diagnostic::error(
                Phase::Syntax,
                codes::MODULE_NAME_MISSING,
                Span::new(file, 0, 0),
                format!(
                    "this module needs a header, such as `module {} exposing (..)`",
                    module.name
                ),
            ));
            module.name.clone()
        }
        (Some((written, span)), true) => {
            if written != module.name {
                diags.push(Diagnostic::error(
                    Phase::Syntax,
                    codes::MODULE_NAME_MISMATCH,
                    span,
                    format!(
                        "this file should be named after `{written}`, but its path says `{}`",
                        module.name
                    ),
                ));
            }
            module.name.clone()
        }
        (Some((written, _)), false) => written,
        (None, false) => "Main".to_owned(),
    };
    let ok = !diags.iter().any(|d| d.kind == DiagKind::Error && d.phase == Phase::Syntax);
    let analyzable = ok || tree.analyzable();
    let imports =
        if analyzable { imports_of(&tree, source.bytes(), file, project, p) } else { Vec::new() };
    Parsed { tree, local, diagnostics: diags, name, imports, ok, analyzable }
}

/// Phase 1 for the modules of `wave`, in parallel.
fn parse_wave<'s>(
    project: &Project,
    order: &[(usize, usize)],
    sources: &'s [OnceLock<SourceText>],
    (threads, meter): (usize, &Meter),
    wave: &[usize],
    parsed: &mut [Option<Parsed<'s>>],
) {
    let bytes: usize =
        wave.iter().map(|&i| project.packages[order[i].0].modules[order[i].1].bytes.len()).sum();
    let workers = threads.min(1 + bytes / BYTES_PER_WORKER);
    meter.workers(workers.clamp(1, wave.len().max(1)));
    let out = parallel_map(workers, wave.len(), |k| {
        meter.job(|| parse_one(project, order, sources, wave[k]))
    });
    for (&i, p) in wave.iter().zip(out) {
        parsed[i] = Some(p);
    }
}

/// Checks a project. Never fails: every problem is a diagnostic or a verdict.
pub fn check(project: &Project, options: &Options) -> ProjectResult {
    nuni_base::on_big_stack(|| check_on_this_thread(project, options))
}

fn check_on_this_thread(project: &Project, options: &Options) -> ProjectResult {
    let start = Instant::now();
    let parse_meter = Meter::default();
    // Modules in sorted (package, module) order: this order fixes symbol IDs and outputs.
    let mut order: Vec<(usize, usize)> = project
        .packages
        .iter()
        .enumerate()
        .flat_map(|(p, pkg)| (0..pkg.modules.len()).map(move |m| (p, m)))
        .collect();
    order.sort_by(|a, b| {
        let ka = (&project.packages[a.0].name, &project.packages[a.0].modules[a.1].name);
        let kb = (&project.packages[b.0].name, &project.packages[b.0].modules[b.1].name);
        ka.cmp(&kb)
    });
    let threads = options.threads.max(1);
    let n = order.len();

    // Phases 1 and 2 as a crawl, the way Elm's builder crawls (`Build.hs:255-333`): parse the
    // root package's modules, resolve their imports, then parse the dependency modules they
    // reach, until nothing new is reached. A dependency module nothing imports is never read.
    // The set parsed depends only on the graph, never on scheduling.
    let sources: Vec<OnceLock<SourceText>> = (0..n).map(|_| OnceLock::new()).collect();
    let mut parsed: Vec<Option<Parsed<'_>>> = (0..n).map(|_| None).collect();
    let mut targets: Vec<Vec<Target>> = vec![Vec::new(); n];
    let mut shadowed: Vec<Option<usize>> = vec![None; n];
    let mut wave: Vec<usize> = (0..n).filter(|&i| order[i].0 == project.root).collect();
    let mut queued = vec![false; n];
    for &i in &wave {
        queued[i] = true;
    }
    parse_wave(project, &order, &sources, (threads, &parse_meter), &wave, &mut parsed);
    // Every module's name: dependency modules are named by their paths, the root package's
    // (all parsed now) by their headers when standalone.
    let all_names: Vec<String> = (0..n)
        .map(|i| match &parsed[i] {
            Some(p) => p.name.clone(),
            None => project.packages[order[i].0].modules[order[i].1].name.clone(),
        })
        .collect();
    let scope = imports::Scope::new(project, order.iter().map(|&(p, _)| p).collect(), &all_names);
    loop {
        let mut next = Vec::new();
        for &i in &wave {
            let p = parsed[i].as_mut().expect("parsed in this wave");
            // A shadowed module is never read (`Build.hs:276-278`), as in Elm. A syntax-broken
            // one is never part of the graph Elm checks; when its header and imports parsed, its
            // imports are still followed, so its other declarations can be analyzed (the
            // modules only it reaches are hidden from the results).
            shadowed[i] = scope.shadowed(i, &p.name);
            if !p.analyzable || shadowed[i].is_some() {
                continue;
            }
            targets[i] = scope.resolve(i, &p.imports, &mut p.diagnostics);
            for t in &targets[i] {
                if let Target::Module(m) = *t
                    && !queued[m]
                {
                    queued[m] = true;
                    next.push(m);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        next.sort_unstable();
        parse_wave(project, &order, &sources, (threads, &parse_meter), &next, &mut parsed);
        wave = next;
    }
    drop(scope);
    let parse = parse_meter.phase("parse", start.elapsed());
    let resolve_start = Instant::now();
    // Cycles, and the modules Elm reads, over the syntax-clean modules only.
    let broken: Vec<bool> = parsed.iter().map(|p| p.as_ref().is_some_and(|p| !p.ok)).collect();
    let clean_targets: Vec<Vec<Target>> = targets
        .iter()
        .enumerate()
        .map(|(i, t)| if broken[i] { Vec::new() } else { t.clone() })
        .collect();
    let in_cycle = imports::cycles(&clean_targets, &queued);
    let mut visible = vec![false; n];
    let mut stack: Vec<usize> = (0..n).filter(|&i| order[i].0 == project.root).collect();
    while let Some(i) = stack.pop() {
        if std::mem::replace(&mut visible[i], true) {
            continue;
        }
        for t in &clean_targets[i] {
            if let Target::Module(m) = *t
                && !visible[m]
            {
                stack.push(m);
            }
        }
    }

    // Interning, in the sorted order over the modules read.
    let mut interner = match options.interner_seed {
        Some(seed) => Interner::with_seed(seed),
        None => Interner::new(),
    };
    // Merged in the sorted order, so symbol numbers are deterministic; in the I12 test mode
    // (a seeded interner) in a seeded permutation of it, so that no output may depend on it.
    let mut merge_order: Vec<usize> = (0..n).filter(|&i| parsed[i].is_some()).collect();
    if let Some(seed) = options.interner_seed {
        let mut rng = nuni_base::rng::SplitMix64::new(seed ^ 0x05ee_d0ff_11e5);
        for k in (1..merge_order.len()).rev() {
            merge_order.swap(k, rng.below(k + 1));
        }
    }
    for &i in &merge_order {
        if let Some(p) = &mut parsed[i] {
            let remap = interner.merge(&p.local);
            p.tree.name_syms.remap(&remap);
        }
    }
    // The local tables, which borrow the sources, end here.
    let mut read: Vec<Read> = Vec::with_capacity(n);
    for (slot, p) in parsed.into_iter().enumerate() {
        if let Some(Parsed { tree, local, diagnostics, name, ok, analyzable, .. }) = p {
            drop(local);
            read.push(Read { slot, tree, diagnostics, name, ok, analyzable });
        }
    }
    let mut sources: Vec<Option<SourceText>> =
        sources.into_iter().map(OnceLock::into_inner).collect();
    let mut id_of = vec![None; n];
    for (k, r) in read.iter().enumerate() {
        id_of[r.slot] = Some(ModuleId(k as u32));
    }
    let mut slots: Vec<Slot> = Vec::with_capacity(read.len());
    for Read { slot: i, tree, diagnostics, name, ok, analyzable } in read {
        let pk = order[i].0;
        let (author, proj) =
            project.packages[pk].name.split_once('/').unwrap_or(("author", "project"));
        let canonical = nuni_ir::ModuleName {
            author: interner.intern(author),
            project: interner.intern(proj),
            module: interner.intern(&name),
        };
        let mut imports = Vec::new();
        let mut slot_targets = Vec::with_capacity(targets[i].len());
        for t in &targets[i] {
            if let Target::Module(m) = *t {
                let id = id_of[m].expect("every import target is read");
                if !imports.contains(&id) {
                    imports.push(id);
                }
                slot_targets.push(Some(id));
            } else {
                slot_targets.push(None);
            }
        }
        let through = if pk == project.root {
            options.through
        } else {
            options.through.min(DEPENDENCY_CEILING)
        };
        // Through Syntax, the import graph decides nothing: no Imports diagnostics, cycles or
        // import errors (and, in the scheduler, no blocking).
        let graph = through >= Phase::Imports;
        let mut diagnostics = diagnostics;
        if !graph {
            diagnostics.retain(|d| d.phase != Phase::Imports);
        }
        // Elm never reads a shadowed module (`Build.hs:276-278`): blocked, whatever it holds.
        let diagnostics = if shadowed[i].is_some() { Vec::new() } else { diagnostics };
        let decided = if shadowed[i].is_some() {
            graph.then_some(Verdict::Blocked).or(Some(Verdict::Accept))
        } else if !ok {
            Some(Verdict::Reject(Phase::Syntax))
        } else if graph && in_cycle[i] {
            // Elm looks for cycles before checking any module (`Build.hs:574-585`), so a
            // cycle member is a project error even when it also has import errors.
            Some(Verdict::ProjectError)
        } else if graph && targets[i].contains(&Target::Problem) {
            Some(Verdict::Reject(Phase::Imports))
        } else {
            None
        };
        slots.push(Slot {
            package: pk,
            name,
            canonical,
            file: FileId(i as u32),
            source: sources[i].take().expect("read modules have a source"),
            tree,
            diagnostics,
            imports,
            targets: slot_targets,
            defaults: defaults_of(project, pk),
            kernel: parse_options(&project.packages[pk].name).kernel,
            decided,
            shadowed_by: shadowed[i],
            through,
            trusted: pk != project.root,
            // Broken but analyzable, with every import resolved: analyzed once its imports
            // finish `Accept`.
            recover: !ok
                && analyzable
                && graph
                && shadowed[i].is_none()
                && !targets[i].contains(&Target::Problem),
            hidden: !visible[i],
        });
    }

    // Phase 3.
    let resolve = Meter::serial("resolve", resolve_start.elapsed());
    let analyze_start = Instant::now();
    let analyze_meter = Meter::default();
    let analyzed = schedule::run(&slots, &interner, options, (threads, &analyze_meter));
    let analyze = analyze_meter.phase("analyze", analyze_start.elapsed());
    let finish_start = Instant::now();

    let keep = options.retain == Retain::TypedIr;
    let mut modules = Vec::with_capacity(slots.len());
    let mut interfaces = Vec::with_capacity(slots.len());
    for (k, (slot, out)) in slots.into_iter().zip(analyzed).enumerate() {
        let id = ModuleId(k as u32);
        let mut diagnostics = slot.diagnostics;
        diagnostics.extend(out.diagnostics);
        diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let interface = out.interface.unwrap_or_else(|| empty_interface(id, slot.canonical));
        debug_assert_eq!(interface.canonical, slot.canonical, "an interface names its module");
        interfaces.push(interface);
        let line_index = LineIndex::new(slot.source.bytes(), &slot.tree.tokens.cr_ranges);
        modules.push(ModuleOutcome {
            package: slot.package,
            name: slot.name,
            id,
            file: slot.file,
            verdict: out.verdict.expect("every module gets a verdict"),
            diagnostics,
            imports: slot.imports,
            typed: if keep { out.typed } else { None },
            source: slot.source,
            line_index,
            tree: keep.then_some(slot.tree),
            shadowed_by: slot.shadowed_by,
            hidden: slot.hidden,
        });
    }
    // Phases 1 and 2's sources and trees moved into the slots, so nothing large is left to
    // free here; dropping the result is the caller's (the CLI's `output`, or its exit).
    let finish = Meter::serial("finish", finish_start.elapsed());
    ProjectResult { modules, interfaces, interner, timings: vec![parse, resolve, analyze, finish] }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(kind: DiagKind, phase: Phase) -> Diagnostic {
        Diagnostic {
            kind,
            ..Diagnostic::error(phase, codes::PARSE_ERROR, Span::new(FileId(0), 0, 0), "")
        }
    }

    #[test]
    fn verdict_precedence() {
        use DiagKind::*;
        assert_eq!(verdict(&[]), Verdict::Accept);
        assert_eq!(
            verdict(&[d(Error, Phase::Types), d(Error, Phase::Names)]),
            Verdict::Reject(Phase::Names)
        );
        // Own syntax errors win over everything, limits included.
        assert_eq!(
            verdict(&[d(Limit, Phase::Types), d(Error, Phase::Syntax)]),
            Verdict::Reject(Phase::Syntax)
        );
        // Limits win over later-phase errors.
        assert_eq!(verdict(&[d(Error, Phase::Types), d(Limit, Phase::Types)]), Verdict::Limit);
        assert_eq!(
            verdict(&[d(Internal, Phase::Names), d(Limit, Phase::Types)]),
            Verdict::Internal
        );
        assert_eq!(verdict(&[d(Error, Phase::Types)]), Verdict::Reject(Phase::Types));
    }
}

#[cfg(test)]
mod options_tests {
    #[test]
    fn options_follow_the_package_name() {
        let o = super::parse_options("elm/core");
        assert!(o.package && o.kernel);
        let o = super::parse_options("elm-explorations/test");
        assert!(o.package && o.kernel);
        let o = super::parse_options("rtfeldman/elm-css");
        assert!(o.package && !o.kernel);
        let o = super::parse_options("app");
        assert!(!o.package && !o.kernel);
    }
}

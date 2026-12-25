//! The driver: a pure function from an in-memory [`Project`] to per-module results.
//!
//! It touches no filesystem, network or `nuni.toml` (that is `nuni_project`'s job). The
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

mod analyze;
mod backend;
mod crawl;
mod decide;
mod imports;
mod listing;
mod messages;
mod module;
mod pool;
mod schedule;
mod session;

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use nuni_base::{DiagKind, Diagnostic, FileId, Interner, LineIndex, ModuleId, Phase};
use nuni_ir::{Interface, TypedIr};
use nuni_syntax::{SourceText, SyntaxTree};

use analyze::Analyzed;
pub use backend::{Build, BuildOptions, Roots, Stages, backend, build, monomorphic_roots};
pub use listing::{Line, Listed, Listing, listing};
pub use module::defaults_of;
use module::{Module, header_name, parse_one, parse_source, source_text};
pub use session::{Session, SessionOutput};

/// One module's source.
#[derive(Clone, Debug)]
pub struct ModuleSource {
    /// The dotted module name its path implies (`src/A/B.nuni` is `A.B`). Ignored for a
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

/// Where a package comes from, which says how far it is trusted.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Origin {
    /// It is part of the compiler, or was accepted by another: its modules are checked through
    /// [`DEPENDENCY_CEILING`], and a type error in one is the compiler's and stops nothing.
    #[default]
    Library,
    /// A directory of the same author: checked as the root package is.
    Path,
    /// A copy of somebody's repository: checked as the root package is, and it may not use
    /// `Debug`.
    Fetched,
}

/// Another name for a dependency's module.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rename {
    /// The dependency, by index.
    pub package: usize,
    /// What the dependency calls the module.
    pub theirs: String,
    /// What it is imported as.
    pub ours: String,
}

/// A package (or the root application) and its modules.
#[derive(Clone, Debug, Default)]
pub struct Package {
    /// `author/project`, or the application's name.
    pub name: String,
    /// Indices of the packages it depends on directly.
    pub direct_deps: Vec<usize>,
    /// The modules of its direct dependencies that it imports under names of its own.
    pub renames: Vec<Rename>,
    /// Where it comes from; nothing asks the root's.
    pub origin: Origin,
    /// Modules it exposes to its dependents.
    pub exposed: Vec<String>,
    /// Modules for which a kernel `.js` file exists (`Elm.Kernel.*` imports).
    pub kernel_modules: Vec<String>,
    /// Its modules.
    pub modules: Vec<ModuleSource>,
    /// Those of `modules` that are tests or benchmarks, by name. Only they import each other.
    pub test_modules: Vec<String>,
    /// Those of `direct_deps` that only they import.
    pub test_deps: Vec<usize>,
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

impl Package {
    /// What this package calls module `name` of its dependency `package`.
    pub fn name_of<'a>(&'a self, package: usize, name: &'a str) -> &'a str {
        let rename = self.renames.iter().find(|r| r.package == package && r.theirs == name);
        rename.map_or(name, |r| &r.ours)
    }
}

/// The last phase analysis runs for modules of an [`Origin::Library`] (plan M3-D1, M4-D4):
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
    /// of a library stop at [`DEPENDENCY_CEILING`] if it comes first.
    pub through: Phase,
    /// Faults injected into the check, for the driver's robustness tests.
    #[doc(hidden)]
    pub inject: Inject,
}

/// Faults the robustness tests inject into a check, by module name: into phase 1's parses,
/// phase 2, the pools' bookkeeping, and phase 3's analyses.
#[doc(hidden)]
#[derive(Clone, Debug, Default)]
pub struct Inject {
    /// Analysis of these modules panics.
    pub panic: Vec<String>,
    /// Parsing these modules panics (phase 1).
    pub parse_panic: Vec<String>,
    /// Phase 2 panics, outside any job: the check must crash, never hang.
    pub resolve_panic: bool,
    /// A pool's bookkeeping panics after the job of these modules, outside any job, while
    /// other workers wait: the stop flag must end the pool.
    pub bookkeeping_panic: Vec<(Pool, String)>,
    /// Analysis of these modules ends in a work limit.
    pub limit: Vec<String>,
}

impl Inject {
    /// Whether `pool`'s bookkeeping panics after module `name`'s job.
    pub(crate) fn bookkeeping(&self, pool: Pool, name: &str) -> bool {
        self.bookkeeping_panic.iter().any(|(p, n)| *p == pool && n == name)
    }
}

/// A worker pool, for [`Inject::bookkeeping_panic`].
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pool {
    /// Phase 1's crawl.
    Crawl,
    /// Phase 3's analysis.
    Analyze,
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
    /// For a module a direct dependency's module of the same name shadows (its package's
    /// dependency, for a root or a dependency module): that dependency's package index. Elm never reads this file (`Build.hs:276-278`), so the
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

impl ProjectResult {
    /// What [`nuni_ir::display_scheme`] prints of `context`, whose variables `quant` gives.
    pub fn context_names(
        &self,
        context: &[nuni_ir::Pred],
        quant: impl Fn(usize) -> nuni_ir::TypeId,
    ) -> Vec<(nuni_base::Symbol, nuni_ir::TypeId)> {
        let named = context.iter().filter_map(|p| {
            let home = self.interfaces.get(p.class.module.0 as usize)?;
            let class = home.classes.get(p.class.item.index() as usize)?;
            Some((class.name, quant(p.var as usize)))
        });
        named.collect()
    }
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
        let (mut tree, _, line_index) = parse_source(&source, file, parse_options("app"));
        diagnostics.append(&mut tree.diagnostics);
        diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let name = header_name(&tree, source.bytes(), file).map_or("Main".to_owned(), |(n, _)| n);
        ParsedFile { name, source, tree, diagnostics, line_index }
    })
}

/// The message of a caught panic.
pub(crate) fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".to_owned())
}

/// An empty interface, for a module that was not analyzed (or whose analysis panicked).
fn empty_interface(module: ModuleId, canonical: nuni_ir::ModuleName) -> Arc<Interface> {
    Arc::new(Interface::empty(module, canonical))
}

/// Checks a project. Never fails: every problem is a diagnostic or a verdict.
pub fn check(project: &Project, options: &Options) -> ProjectResult {
    nuni_base::on_big_stack(|| check_on_this_thread(project, options))
}

/// Every module of `project` as (package, module) indices, sorted by (package name, module
/// name): this order fixes file IDs, symbol IDs and outputs.
fn sorted_order(project: &Project) -> Vec<(usize, usize)> {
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
    order
}

fn check_on_this_thread(project: &Project, options: &Options) -> ProjectResult {
    let start = Instant::now();
    let order = sorted_order(project);

    // Phase 1, the crawl (`crawl.rs`): from the root package's modules to every module they
    // reach, each parsed once and its imports resolved as soon as it is.
    let parse_meter = Meter::default();
    let sources: Vec<OnceLock<SourceText>> = order.iter().map(|_| OnceLock::new()).collect();
    let empty = SourceText::new(Vec::new()).expect("an empty source");
    let crawled = crawl::crawl(project, &order, &sources, &empty, options, &parse_meter);
    let parse = parse_meter.phase("parse", start.elapsed());

    // Phase 2: the graph, the merge and each module's decision.
    let resolve_start = Instant::now();
    let (mut modules, interner) = resolve(project, options, &order, crawled);
    // The local tables, which borrowed the sources, are gone: the sources move into the
    // records (a module whose parse panicked keeps the empty one its tree was lexed from).
    let mut sources: Vec<Option<SourceText>> =
        sources.into_iter().map(OnceLock::into_inner).collect();
    for m in modules.iter_mut().filter(|m| !m.panicked) {
        if let Some(source) = sources[m.file.0 as usize].take() {
            m.source = source;
        }
    }
    let resolve = Meter::serial("resolve", resolve_start.elapsed());

    // Phase 3 (`schedule.rs`).
    let analyze_start = Instant::now();
    let analyze_meter = Meter::default();
    let analyzed = schedule::run(&modules, &interner, options, &analyze_meter);
    let analyze = analyze_meter.phase("analyze", analyze_start.elapsed());

    let finish_start = Instant::now();
    let (modules, interfaces) = outcomes(modules, analyzed, options.retain);
    // The sources and trees moved into the records, so nothing large is left to free here;
    // dropping the result is the caller's (the CLI's `output`, or its exit).
    let finish = Meter::serial("finish", finish_start.elapsed());
    ProjectResult { modules, interfaces, interner, timings: vec![parse, resolve, analyze, finish] }
}

/// Phase 2 (serial): cycles and the modules Elm reads, over the syntax-clean modules; the merge
/// of the local tables into the session interner; each module read settled. The records come
/// back indexed by `ModuleId` (the unread modules drop out), with the interner.
fn resolve(
    project: &Project,
    options: &Options,
    order: &[(usize, usize)],
    crawled: crawl::Crawled<'_>,
) -> (Vec<Module>, Interner) {
    if options.inject.resolve_panic {
        panic!("injected by the robustness test");
    }
    let crawl::Crawled { mut modules, locals, targets } = crawled;
    let n = order.len();
    // The import graph of the syntax-clean modules: a syntax-broken module imports nothing.
    let edges: Vec<Vec<u32>> = modules
        .iter()
        .zip(&targets)
        .map(|(m, ts)| match m {
            Some(m) if !m.ok => Vec::new(),
            _ => imports::edges_of(ts),
        })
        .collect();
    let cycles = imports::components(&edges);
    let mut visible = vec![false; n];
    let mut stack: Vec<usize> = (0..n).filter(|&i| order[i].0 == project.root).collect();
    while let Some(i) = stack.pop() {
        if std::mem::replace(&mut visible[i], true) {
            continue;
        }
        stack.extend(edges[i].iter().map(|&m| m as usize).filter(|&m| !visible[m]));
    }

    // Merged in the sorted order, so symbol numbers are deterministic; in the I12 test mode
    // (a seeded interner) in a seeded permutation of it, so that no output may depend on it.
    let mut interner = match options.interner_seed {
        Some(seed) => Interner::with_seed(seed),
        None => Interner::new(),
    };
    let mut merge_order: Vec<usize> = (0..n).filter(|&i| modules[i].is_some()).collect();
    if let Some(seed) = options.interner_seed {
        let mut rng = nuni_base::rng::SplitMix64::new(seed ^ 0x05ee_d0ff_11e5);
        for k in (1..merge_order.len()).rev() {
            merge_order.swap(k, rng.below(k + 1));
        }
    }
    for &i in &merge_order {
        let (Some(m), Some(local)) = (&mut modules[i], &locals[i]) else {
            unreachable!("a module read has its local table")
        };
        let remap = interner.merge(local);
        m.tree.name_syms.remap(&remap);
    }

    let mut id_of = vec![None; n];
    for (k, i) in (0..n).filter(|&i| modules[i].is_some()).enumerate() {
        id_of[i] = Some(ModuleId(k as u32));
    }
    let mut modules: Vec<Module> = modules.into_iter().flatten().collect();
    for m in &mut modules {
        let i = m.file.0 as usize;
        let id = |t: usize| Some(id_of[t].expect("every import target is read"));
        let cycle = cycles[i].map(|c| (c, &cycles[..]));
        m.settle(project, &mut interner, options.through, &targets[i], id, cycle);
        m.hidden = !visible[i];
    }
    (modules, interner)
}

/// The records and phase 3's outcomes as results: each module's diagnostics sorted, and its
/// interface (an empty one when it was not analyzed) by `ModuleId`.
fn outcomes(
    modules: Vec<Module>,
    analyzed: Vec<schedule::Outcome>,
    retain: Retain,
) -> (Vec<ModuleOutcome>, Vec<Arc<Interface>>) {
    let keep = retain == Retain::TypedIr;
    let mut outcomes = Vec::with_capacity(modules.len());
    let mut interfaces = Vec::with_capacity(modules.len());
    for (k, (m, out)) in modules.into_iter().zip(analyzed).enumerate() {
        let id = ModuleId(k as u32);
        let canonical = m.canonical();
        let mut diagnostics = m.diagnostics;
        diagnostics.extend(out.analyzed.diagnostics);
        diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let interface = out.analyzed.interface.unwrap_or_else(|| empty_interface(id, canonical));
        debug_assert_eq!(interface.canonical, canonical, "an interface names its module");
        interfaces.push(interface);
        outcomes.push(ModuleOutcome {
            package: m.package,
            name: m.name,
            id,
            file: m.file,
            verdict: out.verdict.expect("every module gets a verdict"),
            diagnostics,
            imports: m.imports,
            typed: if keep { out.analyzed.typed } else { None },
            source: m.source,
            line_index: m.line_index,
            tree: keep.then_some(m.tree),
            shadowed_by: m.shadowed_by,
            hidden: m.hidden,
        });
    }
    (outcomes, interfaces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nuni_base::{Span, codes};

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
        // A note decides nothing, in any phase.
        let notes = Phase::ALL.map(|p| d(Note, p));
        assert_eq!(verdict(&notes), Verdict::Accept);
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

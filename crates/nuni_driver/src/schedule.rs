//! Phase 3: a ready queue behind one mutex and condvar (architecture: Concurrency model).
//!
//! A module decided in phase 2 finishes at once. Any other waits for its imports to finish;
//! then it is `Blocked` if one of them did not finish `Accept`, and otherwise it is analyzed.
//! Its interface is stored before its dependents are released. Cycle members are decided, so
//! the rest of the graph is acyclic and the pool always drains. A syntax-broken module is also
//! analyzed for its diagnostics, nothing waiting for that analysis: a *recovering* one (its
//! header and imports parsed and resolved, plan M5) once every import finished `Accept`, with
//! their interfaces, and not at all otherwise; any other against no imports, keeping only its
//! limits and internal errors. Such an analysis is queued in the same step that finishes its
//! last import, before the count of unfinished modules can reach zero, so no worker leaves
//! while one is pending.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex};

use nuni_base::{DiagKind, Diagnostic, Interner, ModuleId, Phase, Span, codes};
use nuni_ir::{Interface, TypedIr};

use crate::{Module, Options, Verdict, verdict};

/// What phase 3 produced for one module.
#[derive(Default)]
pub(crate) struct Analyzed {
    pub verdict: Option<Verdict>,
    pub diagnostics: Vec<Diagnostic>,
    pub typed: Option<TypedIr>,
    pub interface: Option<Arc<Interface>>,
}

struct Queue {
    /// Modules whose imports all finished `Accept`, to analyze.
    ready: Vec<usize>,
    /// Syntax-broken modules to analyze for their diagnostics only.
    extra: Vec<usize>,
    /// Recovering modules whose imports all finished `Accept`, to analyze with them.
    recovering: Vec<usize>,
    /// Modules without a verdict yet.
    unfinished: usize,
    /// Per module: imports not finished yet.
    waiting: Vec<u32>,
    /// Per module: whether an import finished with a verdict other than `Accept`.
    blocked: Vec<bool>,
    results: Vec<Analyzed>,
    /// Set by a panic outside an analysis (the queue's own bookkeeping): every worker leaves,
    /// so the scope joins and re-raises it instead of waiting forever.
    stop: bool,
}

/// Sets [`Queue::stop`] when a worker unwinds outside an analysis.
struct StopOnPanic<'a>(&'a Mutex<Queue>, &'a Condvar);

impl Drop for StopOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
            self.1.notify_all();
        }
    }
}

/// Gives every module a verdict; results are indexed like `modules`.
pub(crate) fn run(
    modules: &[Module],
    interner: &Interner,
    options: &Options,
    (threads, meter): (usize, &crate::Meter),
) -> Vec<Analyzed> {
    let n = modules.len();
    // Phase 3 reads the interner only, so the field order is fixed for the session.
    let field_rank = nuni_types::field_rank(interner);
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, s) in modules.iter().enumerate() {
        for m in &s.imports {
            dependents[m.0 as usize].push(i);
        }
    }
    let mut q = Queue {
        ready: Vec::new(),
        extra: Vec::new(),
        recovering: Vec::new(),
        unfinished: n,
        // Through Syntax the graph decides nothing, so nothing waits (cycles are not decided
        // then, and their members would wait on each other).
        waiting: modules
            .iter()
            .map(|s| if waits(s) || s.recover { s.imports.len() as u32 } else { 0 })
            .collect(),
        blocked: vec![false; n],
        results: (0..n).map(|_| Analyzed::default()).collect(),
        stop: false,
    };
    for (i, s) in modules.iter().enumerate() {
        match s.decided {
            Some(v) => {
                if v == Verdict::Reject(Phase::Syntax) && s.through >= Phase::Names {
                    if !s.recover {
                        q.extra.push(i);
                    } else if s.imports.is_empty() {
                        q.recovering.push(i);
                    }
                }
                finish(&mut q, &dependents, modules, i, v);
            }
            None if s.imports.is_empty() || !waits(s) => q.ready.push(i),
            None => {}
        }
    }
    // Pop in module order (I8 holds regardless; this keeps one-thread runs predictable).
    q.ready.reverse();
    q.extra.reverse();
    q.recovering.reverse();

    let queue = Mutex::new(q);
    let wake = Condvar::new();
    let work = || {
        let _guard = StopOnPanic(&queue, &wake);
        loop {
            let job = {
                let mut g = queue.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if g.stop {
                        break None;
                    }
                    if let Some(i) = g.ready.pop() {
                        break Some((i, Job::Counted));
                    }
                    if let Some(i) = g.recovering.pop() {
                        break Some((i, Job::Recovering));
                    }
                    if let Some(i) = g.extra.pop() {
                        break Some((i, Job::Alone));
                    }
                    if g.unfinished == 0 {
                        break None;
                    }
                    g = wake.wait(g).unwrap_or_else(|e| e.into_inner());
                }
            };
            let Some((i, job)) = job else {
                wake.notify_all();
                return;
            };
            // The imports' published interfaces (every import has finished `Accept`).
            let ifaces: Vec<Option<Arc<Interface>>> = {
                let g = queue.lock().unwrap_or_else(|e| e.into_inner());
                let s = &modules[i];
                if job != Job::Alone {
                    s.targets
                        .iter()
                        .map(|t| t.and_then(|m| g.results[m.0 as usize].interface.clone()))
                        .collect()
                } else {
                    Vec::new()
                }
            };
            let out =
                meter.job(|| analyze(&modules[i], i, interner, &field_rank, options, &ifaces));
            let mut g = queue.lock().unwrap_or_else(|e| e.into_inner());
            if options.inject.schedule_panic.contains(&modules[i].name) {
                panic!("injected by the robustness test, outside an analysis");
            }
            match job {
                Job::Recovering => {
                    // Its errors are real (S3); the syntax error still decides its verdict.
                    // Its interface is kept for the results (its typed IR names its own values
                    // through it); no importer reads it, since every importer is `Blocked`.
                    let r = &mut g.results[i];
                    r.diagnostics = out.diagnostics;
                    r.typed = out.typed;
                    r.interface = out.interface;
                }
                Job::Counted => {
                    // The module's own phase 1–2 diagnostics (a size limit) count too.
                    let all: Vec<Diagnostic> = modules[i]
                        .diagnostics
                        .iter()
                        .chain(&out.diagnostics)
                        .filter(|d| {
                            !(modules[i].trusted
                                && d.phase == Phase::Types
                                && d.kind == DiagKind::Error)
                        })
                        .cloned()
                        .collect();
                    g.results[i] = out;
                    finish(&mut g, &dependents, modules, i, verdict(&all));
                }
                Job::Alone => {
                    // Analyzed against no imports, its errors would be noise beside the syntax
                    // error that decides it; internal errors and limits are still nuni's to
                    // see.
                    let r = &mut g.results[i];
                    r.diagnostics =
                        out.diagnostics.into_iter().filter(|d| d.kind != DiagKind::Error).collect();
                    r.typed = out.typed;
                }
            }
            drop(g);
            wake.notify_all();
        }
    };
    // Workers for the modules that are analyzed (not decided, and checked past Imports):
    // a thread for a module whose analysis is a no-op costs more than it saves.
    let analyzed = modules
        .iter()
        .filter(|s| {
            s.through >= Phase::Names
                && s.decided.is_none_or(|v| v == Verdict::Reject(Phase::Syntax))
        })
        .count();
    let workers = threads.clamp(1, analyzed.max(1));
    meter.workers(workers);
    if workers == 1 {
        work();
    } else {
        std::thread::scope(|s| {
            for _ in 0..workers {
                std::thread::Builder::new()
                    .stack_size(nuni_base::STACK_SIZE)
                    .spawn_scoped(s, work)
                    .expect("spawning a worker");
            }
        });
    }
    let q = queue.into_inner().unwrap_or_else(|e| e.into_inner());
    assert!(!q.stop, "phase 3 stopped on a panic outside an analysis");
    debug_assert!(
        q.unfinished == 0 && q.ready.is_empty() && q.extra.is_empty() && q.recovering.is_empty()
    );
    q.results
}

/// A worker's job.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    /// A module waiting on its imports, which all finished `Accept`: its verdict.
    Counted,
    /// A recovering syntax-broken module whose imports all finished `Accept`: diagnostics.
    Recovering,
    /// Any other syntax-broken module, against no imports: limits and internal errors only.
    Alone,
}

/// Whether a module waits for its imports: only when its imports can block it.
fn waits(s: &Module) -> bool {
    s.through >= Phase::Imports
}

/// Records module `i`'s verdict and releases the dependents whose last import it was.
/// Iterative: a long chain of blocked modules must not recurse.
fn finish(q: &mut Queue, dependents: &[Vec<usize>], modules: &[Module], i: usize, v: Verdict) {
    let mut stack = vec![(i, v)];
    while let Some((i, v)) = stack.pop() {
        debug_assert!(q.results[i].verdict.is_none(), "a module finishes once");
        q.results[i].verdict = Some(v);
        q.unfinished -= 1;
        for &d in &dependents[i] {
            // A recovering module is decided already; its analysis waits for every import
            // to finish `Accept`, as a counted module's verdict does.
            let counted = modules[d].decided.is_none() && waits(&modules[d]);
            if !modules[d].recover && !counted {
                continue;
            }
            q.blocked[d] |= v != Verdict::Accept;
            q.waiting[d] -= 1;
            if q.waiting[d] > 0 {
                continue;
            }
            if modules[d].recover {
                if !q.blocked[d] && modules[d].through >= Phase::Names {
                    q.recovering.push(d);
                }
            } else if q.blocked[d] {
                stack.push((d, Verdict::Blocked));
            } else {
                q.ready.push(d);
            }
        }
    }
}

/// Analyzes one module through its `through` phase, under `catch_unwind`.
fn analyze(
    module: &Module,
    i: usize,
    interner: &Interner,
    field_rank: &[u32],
    options: &Options,
    ifaces: &[Option<Arc<Interface>>],
) -> Analyzed {
    if module.through < Phase::Names {
        return Analyzed::default();
    }
    // A recovering module (a syntax error, analyzable) reads its imports like any other;
    // an `Alone` one gets no interfaces, so no imports.
    let imports: Vec<nuni_ir::Import<'_>> = module
        .targets
        .iter()
        .zip(ifaces)
        .map(|(t, iface)| nuni_ir::Import {
            module: t.unwrap_or(ModuleId(u32::MAX)),
            interface: iface.as_deref(),
        })
        .collect();
    let input = nuni_canon::ModuleInput {
        module: ModuleId(i as u32),
        file: module.file,
        source: module.source.bytes(),
        tree: &module.tree,
        interner,
        canonical: module.canonical(),
        kernel: module.kernel,
        defaults: module.defaults,
        imports: &imports,
    };
    let types = nuni_types::TypesInput {
        module: input.module,
        file: module.file,
        interner,
        canonical: module.canonical(),
        imports: &imports,
        through: module.through,
        field_rank,
    };
    let inject = &options.inject;
    let run = || {
        if inject.panic.contains(&module.name) {
            panic!("injected by the robustness test");
        }
        let (hir, diagnostics) = nuni_canon::canonicalize(&input);
        let mut out = nuni_types::check(hir, diagnostics, &types);
        if inject.limit.contains(&module.name) {
            out.diagnostics.push(Diagnostic::limit(
                Phase::Names,
                codes::WORK_LIMIT,
                Span::new(module.file, 0, 0),
                "injected by the robustness test".to_owned(),
            ));
        }
        out
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(out) => Analyzed {
            verdict: None,
            diagnostics: out
                .diagnostics
                .into_iter()
                .filter(|d| d.phase <= module.through)
                .collect(),
            // Unless kept, the typed IR is freed here, in parallel, not by `finish`.
            typed: (options.retain == crate::Retain::TypedIr).then_some(out.typed),
            interface: Some(out.interface),
        },
        Err(panic) => {
            let what = crate::panic_message(&*panic);
            Analyzed {
                verdict: None,
                diagnostics: vec![Diagnostic::internal(
                    Phase::Names,
                    Span::new(module.file, 0, 0),
                    format!("internal error: {what}"),
                )],
                typed: None,
                interface: None,
            }
        }
    }
}

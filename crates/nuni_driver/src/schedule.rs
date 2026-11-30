//! Phase 3: a ready queue on the shared pool ([`crate::pool`]; architecture: Concurrency model).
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

use std::sync::Arc;

use nuni_base::{Interner, ModuleId, Phase};
use nuni_ir::Interface;

use crate::decide::{self, Analysis, Decision};
use crate::pool::{self, Next, Workers};
use crate::{Analyzed, Faults, Module, ModuleJob, Options, Pool, Verdict, analyze_module};

/// What phase 3 gives one module: its verdict, and what its analysis produced.
#[derive(Default)]
pub(crate) struct Outcome {
    pub verdict: Option<Verdict>,
    pub analyzed: Analyzed,
}

/// Phase 3's jobs and the verdicts so far.
struct Jobs {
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
    results: Vec<Outcome>,
}

/// Gives every module a verdict; results are indexed like `modules`.
pub(crate) fn run(
    modules: &[Module],
    interner: &Interner,
    options: &Options,
    (threads, meter): (usize, &crate::Meter),
) -> Vec<Outcome> {
    let n = modules.len();
    // Phase 3 reads the interner only, so the field order is fixed for the session.
    let field_rank = nuni_types::field_rank(interner);
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, s) in modules.iter().enumerate() {
        for m in &s.imports {
            dependents[m.0 as usize].push(i);
        }
    }
    let mut q = Jobs {
        ready: Vec::new(),
        extra: Vec::new(),
        recovering: Vec::new(),
        unfinished: n,
        // Through Syntax the graph decides nothing, so nothing waits (cycles are not decided
        // then, and their members would wait on each other).
        waiting: modules
            .iter()
            .map(|m| {
                if decide::needs_imports(m.decision, m.through) {
                    m.imports.len() as u32
                } else {
                    0
                }
            })
            .collect(),
        blocked: vec![false; n],
        results: (0..n).map(|_| Outcome::default()).collect(),
    };
    for (i, m) in modules.iter().enumerate() {
        if let Some(v) = decide::own_verdict(m.decision) {
            finish(&mut q, &dependents, modules, i, v);
        }
        // Released here only if it waits for nothing; otherwise by its last import's `finish`
        // (which may come earlier in this loop).
        if (m.imports.is_empty() || !decide::needs_imports(m.decision, m.through))
            && let Some(v) = release(&mut q, modules, i)
        {
            finish(&mut q, &dependents, modules, i, v);
        }
    }
    // Pop in module order (I8 holds regardless; this keeps one-thread runs predictable).
    q.ready.reverse();
    q.extra.reverse();
    q.recovering.reverse();

    // Workers for the modules that are analyzed (not decided, and checked past Imports):
    // a thread for a module whose analysis is a no-op costs more than it saves.
    let analyzed = modules
        .iter()
        .filter(|m| m.through >= Phase::Names && !matches!(m.decision, Decision::Done(_)))
        .count();
    let workers = threads.clamp(1, analyzed.max(1));
    meter.workers(workers);

    let pool = Workers::new(q, workers);
    let work = || {
        let _guard = pool.guard();
        loop {
            let next = |q: &mut pool::State<Jobs>| {
                if let Some(i) = q.jobs.ready.pop() {
                    Next::Job((i, Analysis::Counted))
                } else if let Some(i) = q.jobs.recovering.pop() {
                    Next::Job((i, Analysis::Recovering))
                } else if let Some(i) = q.jobs.extra.pop() {
                    Next::Job((i, Analysis::Alone))
                } else if q.jobs.unfinished == 0 {
                    Next::Over
                } else {
                    Next::Wait
                }
            };
            let Some(((i, job), q)) = pool.take(next) else { return };
            // The imports' published interfaces (every import has finished `Accept`).
            let ifaces: Vec<Option<Arc<Interface>>> = if job != Analysis::Alone {
                modules[i]
                    .targets
                    .iter()
                    .map(|t| {
                        t.and_then(|m| q.jobs.results[m.0 as usize].analyzed.interface.clone())
                    })
                    .collect()
            } else {
                Vec::new()
            };
            drop(q);
            let m = &modules[i];
            // A recovering module (a syntax error, analyzable) reads its imports like any
            // other; an `Alone` one gets no interfaces, so no imports.
            let imports: Vec<nuni_ir::Import<'_>> = m
                .targets
                .iter()
                .zip(&ifaces)
                .map(|(t, iface)| nuni_ir::Import {
                    module: t.unwrap_or(ModuleId(u32::MAX)),
                    interface: iface.as_deref(),
                })
                .collect();
            let job_input = ModuleJob {
                module: ModuleId(i as u32),
                file: m.file,
                source: m.source.bytes(),
                tree: &m.tree,
                interner,
                canonical: m.canonical(),
                kernel: m.kernel,
                defaults: m.defaults,
                imports: &imports,
                field_rank: &field_rank,
                through: m.through,
                retain: options.retain,
                faults: Faults {
                    panic: options.inject.panic.contains(&m.name),
                    limit: options.inject.limit.contains(&m.name),
                },
            };
            let out = meter.job(|| analyze_module(&job_input));
            let inject = options.inject.bookkeeping(Pool::Analyze, &modules[i].name);
            pool.done(inject, |q| {
                let jobs = &mut q.jobs;
                let m = &modules[i];
                let (v, diagnostics) =
                    decide::conclude(job, &m.diagnostics, m.trusted, out.diagnostics);
                let r = &mut jobs.results[i].analyzed;
                r.diagnostics = diagnostics;
                r.typed = out.typed;
                // A recovering module's interface is kept for the results (its typed IR names
                // its own values through it); no importer reads it, since every importer is
                // `Blocked`. An `Alone` one's, made against no imports, is not.
                if job != Analysis::Alone {
                    r.interface = out.interface;
                }
                if let Some(v) = v {
                    finish(jobs, &dependents, modules, i, v);
                }
            });
            pool.wake_all();
        }
    };
    if workers == 1 {
        work();
    } else {
        std::thread::scope(|s| {
            for _ in 0..workers {
                pool::spawn(s, work);
            }
        });
    }
    let q = pool.into_jobs();
    debug_assert!(
        q.unfinished == 0 && q.ready.is_empty() && q.extra.is_empty() && q.recovering.is_empty()
    );
    q.results
}

/// Records module `i`'s verdict and releases the dependents whose last import it was.
/// Iterative: a long chain of blocked modules must not recurse.
fn finish(q: &mut Jobs, dependents: &[Vec<usize>], modules: &[Module], i: usize, v: Verdict) {
    let mut stack = vec![(i, v)];
    while let Some((i, v)) = stack.pop() {
        debug_assert!(q.results[i].verdict.is_none(), "a module finishes once");
        q.results[i].verdict = Some(v);
        q.unfinished -= 1;
        for &d in &dependents[i] {
            if !decide::needs_imports(modules[d].decision, modules[d].through) {
                continue;
            }
            q.blocked[d] |= v != Verdict::Accept;
            q.waiting[d] -= 1;
            if q.waiting[d] == 0
                && let Some(v) = release(q, modules, d)
            {
                stack.push((d, v));
            }
        }
    }
}

/// Module `i`, its imports finished: queues its analysis, or returns the verdict they give it.
fn release(q: &mut Jobs, modules: &[Module], i: usize) -> Option<Verdict> {
    let m = &modules[i];
    let (v, analysis) = decide::after_imports(m.decision, m.through, !q.blocked[i]);
    match analysis {
        Some(Analysis::Counted) => q.ready.push(i),
        Some(Analysis::Recovering) => q.recovering.push(i),
        Some(Analysis::Alone) => q.extra.push(i),
        None => {}
    }
    v
}

//! Phase 3: a ready queue on the shared pool ([`crate::pool`]; architecture: Concurrency model).
//!
//! A module decided in phase 2 finishes at once. Any other waits for its imports to finish;
//! then it is `Blocked` if one of them did not finish `Accept` (noted on its imports of each
//! such module, [`decide::notes`]), and otherwise it is analyzed.
//! Its interface is stored before its dependents are released. Cycle members are decided, so
//! the rest of the graph is acyclic and the pool always drains. A syntax-broken module is also
//! analyzed for its diagnostics, nothing waiting for that analysis: a *recovering* one (its
//! header and imports parsed and resolved, plan M5) once every import finished `Accept`, with
//! their interfaces, and not at all otherwise; any other against no imports, keeping only its
//! limits and internal errors. Such an analysis is queued in the same step that finishes its
//! last import, before the count of unfinished modules can reach zero, so no worker leaves
//! while one is pending.

use std::sync::Arc;

use elmx_base::{Interner, ModuleId, Phase};
use elmx_ir::Interface;

use crate::decide::{self, Analysis, Decision, Reason};
use crate::pool::{self, Next, Workers};
use crate::{Analyzed, Module, Options, Pool, Verdict, analyze};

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
    /// Syntax-broken modules to analyze against no imports, for their limits and internal
    /// errors only.
    alone: Vec<usize>,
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
    meter: &crate::Meter,
) -> Vec<Outcome> {
    let n = modules.len();
    // Phase 3 reads the interner only, so the field order is fixed for the session.
    let field_rank = elmx_types::field_rank(interner);
    // Only a module whose decision needs its imports' verdicts waits for them, so only it is
    // a dependent. Through Syntax the graph decides nothing, so nothing waits (cycles are not
    // decided then, and their members would wait on each other).
    let waits: Vec<bool> =
        modules.iter().map(|m| decide::needs_imports(m.decision, m.through)).collect();
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, s) in modules.iter().enumerate().filter(|&(i, _)| waits[i]) {
        for m in &s.imports {
            dependents[m.0 as usize].push(i);
        }
    }
    let mut q = Jobs {
        ready: Vec::new(),
        alone: Vec::new(),
        recovering: Vec::new(),
        unfinished: n,
        waiting: modules
            .iter()
            .zip(&waits)
            .map(|(m, &w)| if w { m.imports.len() as u32 } else { 0 })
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
        if (m.imports.is_empty() || !waits[i])
            && let Some(v) = release(&mut q, modules, i)
        {
            finish(&mut q, &dependents, modules, i, v);
        }
    }
    // Pop in module order (I8 holds regardless; this keeps one-thread runs predictable).
    q.ready.reverse();
    q.alone.reverse();
    q.recovering.reverse();

    // Workers for the modules that are analyzed (not decided, and checked past Imports):
    // a thread for a module whose analysis is a no-op costs more than it saves.
    let analyzed = modules
        .iter()
        .filter(|m| m.through >= Phase::Names && !matches!(m.decision, Decision::Done(_)))
        .count();
    let workers = options.threads.clamp(1, analyzed.max(1));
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
                } else if let Some(i) = q.jobs.alone.pop() {
                    Next::Job((i, Analysis::Alone))
                } else if q.jobs.unfinished == 0 {
                    Next::Over
                } else {
                    Next::Wait
                }
            };
            let Some(((i, job), q)) = pool.take(next) else { return };
            // The imports' and the dependencies' published interfaces (every import has
            // finished `Accept`, so every dependency has), cloned under the lock the take still
            // holds; an `Alone` analysis reads none.
            let published = |m: usize| q.jobs.results[m].analyzed.interface.clone();
            let (ifaces, deps): (Vec<Option<Arc<Interface>>>, Vec<Arc<Interface>>) = if job
                == Analysis::Alone
            {
                (Vec::new(), Vec::new())
            } else {
                let imports_of =
                    |m: usize| modules[m].imports.iter().map(|d| d.0 as usize).collect();
                let roots = imports_of(i);
                (
                    modules[i].targets.iter().map(|t| published(t.as_ref()?.0 as usize)).collect(),
                    analyze::dependencies(roots, imports_of)
                        .into_iter()
                        .filter_map(published)
                        .collect(),
                )
            };
            drop(q);
            let m = &modules[i];
            let interfaces: Vec<Option<&Interface>> = ifaces.iter().map(Option::as_deref).collect();
            let deps: Vec<&Interface> = deps.iter().map(Arc::as_ref).collect();
            let (verdict, analyzed) = meter.job(|| {
                let id = ModuleId(i as u32);
                let others = analyze::Others { imports: &interfaces, deps: &deps };
                m.analyze(id, job, interner, &field_rank, &others, options)
            });
            let inject = options.inject.bookkeeping(Pool::Analyze, &m.name);
            pool.done(inject, |q| {
                q.jobs.results[i].analyzed = analyzed;
                if let Some(v) = verdict {
                    finish(&mut q.jobs, &dependents, modules, i, v);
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
        q.unfinished == 0 && q.ready.is_empty() && q.alone.is_empty() && q.recovering.is_empty()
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

/// Module `i`, its imports finished: queues its analysis, or returns the verdict they give it
/// (and notes a `Blocked` one).
fn release(q: &mut Jobs, modules: &[Module], i: usize) -> Option<Verdict> {
    let m = &modules[i];
    let (v, analysis) = decide::after_imports(m.decision, m.through, !q.blocked[i]);
    if v == Some(Verdict::Blocked) {
        let accepted = |t: ModuleId| q.results[t.0 as usize].verdict == Some(Verdict::Accept);
        let notes =
            decide::notes(m, Reason::Blocked, |k| m.targets[k].is_some_and(|t| !accepted(t)));
        q.results[i].analyzed.diagnostics = notes;
    }
    match analysis {
        Some(Analysis::Counted) => q.ready.push(i),
        Some(Analysis::Recovering) => q.recovering.push(i),
        Some(Analysis::Alone) => q.alone.push(i),
        None => {}
    }
    v
}

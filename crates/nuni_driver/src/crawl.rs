//! Phase 1 as one pipelined crawl (plan M6, Scheduling): the way Elm's builder crawls
//! (`Build.hs:255-333`), a module is parsed, its imports resolved against the package scopes,
//! and every module it reaches queued at once; a dependency module nothing imports is never
//! parsed. One queue, behind one mutex and condvar, feeds a pool whose workers start only
//! when ready jobs outnumber idle workers, up to `threads`.
//!
//! The crawl ends when every queued module is parsed (queued equals parsed, under the mutex).
//! The set parsed depends only on the graph, never on scheduling, and each module's results
//! only on its own source and the scopes, so the outputs do not depend on the thread count
//! (I8). Every job runs under `catch_unwind`: a panic gives the module an `Internal`
//! diagnostic and follows none of its imports. A panic outside a job (the queue's own
//! bookkeeping) sets the stop flag and wakes every worker, so the scope joins and re-raises
//! it: the crawl crashes visibly, never hangs.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Condvar, Mutex};

use nuni_base::{Diagnostic, FileId, Phase, Span};
use nuni_syntax::SourceText;

use crate::imports::{Scope, Target};
use crate::{Meter, Options, Parsed, Project, panic_message, parse_one};

/// What the crawl leaves for phase 2, per module of the sorted order.
pub(crate) struct Crawled<'s> {
    /// The modules parsed (reached).
    pub parsed: Vec<Option<Parsed<'s>>>,
    /// Each one's resolved imports.
    pub targets: Vec<Vec<Target>>,
    /// The dependency package that shadows it, if one does.
    pub shadowed: Vec<Option<usize>>,
    /// Whether it was reached (parsed).
    pub queued: Vec<bool>,
}

struct Queue<'s> {
    pending: Vec<usize>,
    /// The source bytes of `pending`.
    pending_bytes: usize,
    /// Jobs taken and not yet finished.
    running: usize,
    /// Workers waiting for a job.
    idle: usize,
    /// Workers started.
    started: usize,
    /// Set by a panic outside a job: every worker leaves.
    stop: bool,
    out: Crawled<'s>,
}

/// The shared state of one crawl.
struct Ctx<'a, 's> {
    project: &'a Project,
    order: &'a [(usize, usize)],
    sources: &'s [std::sync::OnceLock<SourceText>],
    /// The source a panicked module is parsed from instead of its own.
    empty: &'s SourceText,
    scope: &'a Scope<'a>,
    options: &'a Options,
    threads: usize,
    meter: &'a Meter,
    queue: Mutex<Queue<'s>>,
    wake: Condvar,
}

/// Source bytes queued per worker before another starts: starting a thread costs about as
/// much as lexing and parsing 10 KiB (M3 CP3), so a new worker needs several times that.
const BYTES_PER_WORKER: usize = 64 << 10;

impl Ctx<'_, '_> {
    fn bytes(&self, i: usize) -> usize {
        let (p, m) = self.order[i];
        self.project.packages[p].modules[m].bytes.len()
    }
}

/// Sets the stop flag when a worker unwinds outside a job, so no other worker waits forever.
struct StopOnPanic<'c, 'a, 's>(&'c Ctx<'a, 's>);

impl Drop for StopOnPanic<'_, '_, '_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.queue.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
            self.0.wake.notify_all();
        }
    }
}

/// One module's job: parse it, then (unless it is broken past its imports or shadowed)
/// resolve its imports. A panic anywhere in it is that module's `Internal` error.
fn job<'s>(c: &Ctx<'_, 's>, i: usize) -> (Parsed<'s>, Option<usize>, Vec<Target>) {
    let run = || {
        let (p, m) = c.order[i];
        if c.options.inject.parse_panic.contains(&c.project.packages[p].modules[m].name) {
            panic!("injected by the robustness test");
        }
        let mut parsed = parse_one(c.project, c.order, c.sources, i);
        // A shadowed module is never read (`Build.hs:276-278`), as in Elm. A syntax-broken one
        // is never part of the graph Elm checks; when its header and imports parsed, its
        // imports are still followed, so its other declarations can be analyzed (the modules
        // only it reaches are hidden from the results).
        let shadowed = c.scope.shadowed(i, &parsed.name);
        let targets = if parsed.analyzable && shadowed.is_none() {
            c.scope.resolve(i, &parsed.imports, &mut parsed.diagnostics)
        } else {
            Vec::new()
        };
        (parsed, shadowed, targets)
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(done) => done,
        Err(panic) => {
            let file = FileId(i as u32);
            let (p, m) = c.order[i];
            let opts = crate::parse_options(&c.project.packages[p].name);
            let (tree, local) = nuni_syntax::parse(nuni_syntax::lex(c.empty, file), file, opts);
            let line_index = nuni_base::LineIndex::new(c.empty.bytes(), &tree.tokens.cr_ranges);
            let parsed = Parsed {
                tree,
                local,
                diagnostics: vec![Diagnostic::internal(
                    Phase::Syntax,
                    Span::new(file, 0, 0),
                    format!("internal error: {}", panic_message(&*panic)),
                )],
                name: c.project.packages[p].modules[m].name.clone(),
                imports: Vec::new(),
                ok: true,
                analyzable: false,
                panicked: true,
                line_index,
            };
            (parsed, None, Vec::new())
        }
    }
}

/// A worker: takes jobs until the crawl ends, starting more workers as work appears.
fn work<'scope, 'a, 's>(s: &'scope std::thread::Scope<'scope, '_>, c: &'scope Ctx<'a, 's>)
where
    'a: 'scope,
    's: 'scope,
{
    let _guard = StopOnPanic(c);
    loop {
        let (i, spawn) = {
            let mut q = c.queue.lock().unwrap_or_else(|e| e.into_inner());
            let i = loop {
                if q.stop {
                    return;
                }
                if let Some(i) = q.pending.pop() {
                    q.pending_bytes -= c.bytes(i);
                    q.running += 1;
                    break i;
                }
                if q.running == 0 {
                    // Queued equals parsed: the crawl is over.
                    drop(q);
                    c.wake.notify_all();
                    return;
                }
                q.idle += 1;
                q = c.wake.wait(q).unwrap_or_else(|e| e.into_inner());
                q.idle -= 1;
            };
            // Work left beside this job: the roots' own parallelism starts here.
            (i, should_spawn(c, &mut q))
        };
        if spawn {
            start(s, c);
        }
        let (parsed, shadowed, targets) = c.meter.job(|| job(c, i));
        let mut q = c.queue.lock().unwrap_or_else(|e| e.into_inner());
        let mut pushed = 0;
        for t in &targets {
            if let Target::Module(m) = *t
                && !q.out.queued[m]
            {
                q.out.queued[m] = true;
                q.pending.push(m);
                q.pending_bytes += c.bytes(m);
                pushed += 1;
            }
        }
        // A module is parsed at most once (the `queued` bit above): a second result is a bug.
        assert!(q.out.parsed[i].is_none(), "module {i} parsed twice");
        let name = &c.project.packages[c.order[i].0].modules[c.order[i].1].name;
        if c.options.inject.crawl_panic.contains(name) {
            panic!("injected by the robustness test, outside a job");
        }
        q.out.parsed[i] = Some(parsed);
        q.out.shadowed[i] = shadowed;
        q.out.targets[i] = targets;
        q.running -= 1;
        let over = q.pending.is_empty() && q.running == 0;
        let spawn = should_spawn(c, &mut q);
        drop(q);
        // Wake one waiter per job queued; everyone when the crawl is over.
        if over {
            c.wake.notify_all();
        } else {
            for _ in 0..pushed {
                c.wake.notify_one();
            }
        }
        if spawn {
            start(s, c);
        }
    }
}

/// Whether to start another worker, counting it as started: more ready jobs than idle
/// workers, enough of their bytes to pay for a thread (M6 CP4: the dozen small default imports
/// of elm/core stay on the threads already running), and fewer than `threads`.
fn should_spawn(c: &Ctx<'_, '_>, q: &mut Queue<'_>) -> bool {
    let spawn = q.pending.len() > q.idle
        && q.pending_bytes >= BYTES_PER_WORKER * q.started
        && q.started < c.threads;
    if spawn {
        q.started += 1;
        c.meter.workers(q.started);
    }
    spawn
}

/// Starts a worker on a 64 MiB stack (I5).
fn start<'scope, 'a, 's>(s: &'scope std::thread::Scope<'scope, '_>, c: &'scope Ctx<'a, 's>)
where
    'a: 'scope,
    's: 'scope,
{
    std::thread::Builder::new()
        .stack_size(nuni_base::STACK_SIZE)
        .spawn_scoped(s, move || work(s, c))
        .expect("spawning a worker");
}

/// Crawls from `roots`, the root package's modules. The scopes name every module by its path,
/// a standalone root included: nothing imports a standalone file, and its own name (from its
/// header) is decided by its parse.
#[allow(clippy::too_many_arguments)]
pub(crate) fn crawl<'s>(
    project: &Project,
    order: &[(usize, usize)],
    sources: &'s [std::sync::OnceLock<SourceText>],
    empty: &'s SourceText,
    scope: &Scope<'_>,
    options: &Options,
    (threads, meter): (usize, &Meter),
    roots: Vec<usize>,
) -> Crawled<'s> {
    let n = order.len();
    let mut queued = vec![false; n];
    for &i in &roots {
        queued[i] = true;
    }
    let out = Crawled {
        parsed: (0..n).map(|_| None).collect(),
        targets: vec![Vec::new(); n],
        shadowed: vec![None; n],
        queued,
    };
    let ctx = Ctx {
        project,
        order,
        sources,
        empty,
        scope,
        options,
        threads: threads.max(1),
        meter,
        queue: Mutex::new(Queue {
            pending_bytes: roots
                .iter()
                .map(|&i| project.packages[order[i].0].modules[order[i].1].bytes.len())
                .sum(),
            pending: roots,
            running: 0,
            idle: 0,
            started: 1,
            stop: false,
            out,
        }),
        wake: Condvar::new(),
    };
    meter.workers(1);
    // The calling thread is the first worker (a 64 MiB one: `check` runs on a big stack).
    std::thread::scope(|s| work(s, &ctx));
    let q = ctx.queue.into_inner().unwrap_or_else(|e| e.into_inner());
    assert!(!q.stop, "the crawl stopped on a panic outside a job");
    debug_assert!(q.pending.is_empty() && q.running == 0);
    q.out
}

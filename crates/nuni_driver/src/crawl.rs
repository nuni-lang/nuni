//! Phase 1 as one pipelined crawl (plan M6, Scheduling): the way Elm's builder crawls
//! (`Build.hs:255-333`), a module is parsed, its imports resolved against the package scopes,
//! and every module it reaches queued at once; a dependency module nothing imports is never
//! parsed. One queue on the shared pool ([`crate::pool`]) feeds workers that start only when
//! ready jobs outnumber idle workers, up to `threads`.
//!
//! The crawl ends when every queued module is parsed (queued equals parsed, under the mutex).
//! The set parsed depends only on the graph, never on scheduling, and each module's results
//! only on its own source and the scopes, so the outputs do not depend on the thread count
//! (I8). Every job runs under `catch_unwind`: a panic gives the module an `Internal`
//! diagnostic and follows none of its imports. A panic outside a job crashes the crawl, never
//! hangs it (the pool's stop flag).

use std::panic::{AssertUnwindSafe, catch_unwind};

use nuni_base::{Diagnostic, FileId, LocalInterner, Phase, Span};
use nuni_syntax::SourceText;

use crate::imports::{Scope, Target};
use crate::pool::{self, Next, State, Workers};
use crate::{Meter, Module, Options, Pool, Project, panic_message, parse_one};

/// What the crawl leaves for phase 2, per module of the sorted order.
pub(crate) struct Crawled<'s> {
    /// The modules parsed (reached).
    pub modules: Vec<Option<Module>>,
    /// Their file-local name tables, for the merge.
    pub locals: Vec<Option<LocalInterner<'s>>>,
    /// Each one's resolved imports.
    pub targets: Vec<Vec<Target>>,
    /// Whether it was reached (parsed).
    pub queued: Vec<bool>,
}

/// The crawl's jobs: the modules queued and not yet taken, and what the taken ones left.
struct Jobs<'s> {
    pending: Vec<usize>,
    /// The source bytes of `pending`.
    pending_bytes: usize,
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
    workers: Workers<Jobs<'s>>,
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

/// One module's job: parse it, then (unless it is broken past its imports or shadowed)
/// resolve its imports. A panic anywhere in it is that module's `Internal` error.
fn job<'s>(c: &Ctx<'_, 's>, i: usize) -> (Module, LocalInterner<'s>, Vec<Target>) {
    let run = || {
        let (p, m) = c.order[i];
        if c.options.inject.parse_panic.contains(&c.project.packages[p].modules[m].name) {
            panic!("injected by the robustness test");
        }
        let written = &c.project.packages[p].modules[m];
        let (mut module, local) = parse_one(c.project, p, written, FileId(i as u32), &c.sources[i]);
        // A shadowed module is never read (`Build.hs:276-278`), as in Elm. A syntax-broken one
        // is never part of the graph Elm checks; when its header and imports parsed, its
        // imports are still followed, so its other declarations can be analyzed (the modules
        // only it reaches are hidden from the results).
        module.shadowed_by = c.scope.shadowed(i, &module.name);
        let targets = if module.analyzable && module.shadowed_by.is_none() {
            c.scope.resolve(i, &module.written, &mut module.diagnostics)
        } else {
            Vec::new()
        };
        (module, local, targets)
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(done) => done,
        Err(panic) => {
            let file = FileId(i as u32);
            let (p, m) = c.order[i];
            let opts = crate::parse_options(&c.project.packages[p].name);
            let (tree, local) = nuni_syntax::parse(nuni_syntax::lex(c.empty, file), file, opts);
            let line_index = nuni_base::LineIndex::new(c.empty.bytes(), &tree.tokens.cr_ranges);
            let name = c.project.packages[p].modules[m].name.clone();
            let mut module = Module::new(c.project, p, file, name, tree, line_index);
            module.diagnostics = vec![Diagnostic::internal(
                Phase::Syntax,
                Span::new(file, 0, 0),
                format!("internal error: {}", panic_message(&*panic)),
            )];
            module.panicked = true;
            (module, local, Vec::new())
        }
    }
}

/// A worker: takes jobs until the crawl ends, starting more workers as work appears.
fn work<'scope, 'a, 's>(s: &'scope std::thread::Scope<'scope, '_>, c: &'scope Ctx<'a, 's>)
where
    'a: 'scope,
    's: 'scope,
{
    let _guard = c.workers.guard();
    loop {
        let Some((i, spawn)) = c
            .workers
            .take(|q| match q.jobs.pending.pop() {
                Some(i) => {
                    q.jobs.pending_bytes -= c.bytes(i);
                    Next::Job(i)
                }
                // Queued equals parsed: the crawl is over.
                None if q.running == 0 => Next::Over,
                None => Next::Wait,
            })
            // Work left beside this job: the roots' own parallelism starts here.
            .map(|(i, mut q)| (i, should_spawn(c, &mut q)))
        else {
            return;
        };
        if spawn {
            start(s, c);
        }
        let (module, local, targets) = c.meter.job(|| job(c, i));
        let name = &c.project.packages[c.order[i].0].modules[c.order[i].1].name;
        let inject = c.options.inject.bookkeeping(Pool::Crawl, name);
        let (over, pushed, spawn) = c.workers.done(inject, |q| {
            let mut pushed = 0;
            for t in &targets {
                if let Target::Module(m) = *t
                    && !q.jobs.out.queued[m]
                {
                    q.jobs.out.queued[m] = true;
                    q.jobs.pending.push(m);
                    q.jobs.pending_bytes += c.bytes(m);
                    pushed += 1;
                }
            }
            // A module is parsed at most once (the `queued` bit above): a second result is a
            // bug.
            assert!(q.jobs.out.modules[i].is_none(), "module {i} parsed twice");
            q.jobs.out.modules[i] = Some(module);
            q.jobs.out.locals[i] = Some(local);
            q.jobs.out.targets[i] = targets;
            let over = q.jobs.pending.is_empty() && q.running == 0;
            (over, pushed, should_spawn(c, q))
        });
        // Wake one waiter per job queued; everyone when the crawl is over.
        if over {
            c.workers.wake_all();
        } else {
            for _ in 0..pushed {
                c.workers.wake_one();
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
fn should_spawn(c: &Ctx<'_, '_>, q: &mut State<Jobs<'_>>) -> bool {
    let spawn = q.jobs.pending.len() > q.idle
        && q.jobs.pending_bytes >= BYTES_PER_WORKER * q.started
        && q.started < c.threads;
    if spawn {
        q.started += 1;
        c.meter.workers(q.started);
    }
    spawn
}

/// Starts a crawl worker.
fn start<'scope, 'a, 's>(s: &'scope std::thread::Scope<'scope, '_>, c: &'scope Ctx<'a, 's>)
where
    'a: 'scope,
    's: 'scope,
{
    pool::spawn(s, move || work(s, c));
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
        modules: (0..n).map(|_| None).collect(),
        locals: (0..n).map(|_| None).collect(),
        targets: vec![Vec::new(); n],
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
        workers: Workers::new(
            Jobs {
                pending_bytes: roots
                    .iter()
                    .map(|&i| project.packages[order[i].0].modules[order[i].1].bytes.len())
                    .sum(),
                pending: roots,
                out,
            },
            1,
        ),
    };
    meter.workers(1);
    // The calling thread is the first worker (a 64 MiB one: `check` runs on a big stack).
    std::thread::scope(|s| work(s, &ctx));
    let jobs = ctx.workers.into_jobs();
    debug_assert!(jobs.pending.is_empty());
    jobs.out
}

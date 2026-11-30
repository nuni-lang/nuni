//! What phase 1's crawl and phase 3's analysis share as worker pools (architecture: Concurrency
//! model): one mutex and condvar around the phase's own job lists, the count of jobs running,
//! the workers started and waiting, and a stop flag; the wait loop; the guard that sets the
//! flag; and worker start on a big stack. Each phase keeps what differs: its job lists, when
//! it is over, and when it starts workers (the crawl lazily, by queued bytes; phase 3 a fixed
//! number).
//!
//! A job runs outside the lock and under its phase's own `catch_unwind`, so a panic in it is
//! that module's `Internal` error. A panic outside a job (the pool's own bookkeeping) unwinds
//! the worker through [`StopOnPanic`], which sets the flag and wakes every waiter, so the
//! thread scope joins and re-raises it: the check crashes visibly, never hangs.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::Scope;

/// The state a phase's workers share.
pub(crate) struct Workers<J> {
    state: Mutex<State<J>>,
    wake: Condvar,
}

/// Behind the lock: the phase's job lists and the pool's own counts. `idle` and `started` serve
/// the crawl's lazy spawn policy; phase 3 starts a fixed number and reads neither.
pub(crate) struct State<J> {
    pub jobs: J,
    /// Jobs taken and not yet done.
    pub running: usize,
    /// Workers waiting for a job.
    pub idle: usize,
    /// Workers started.
    pub started: usize,
    /// Set by a panic outside a job: every worker leaves.
    stop: bool,
}

/// What a phase's job lists offer a worker.
pub(crate) enum Next<T> {
    /// A job to run.
    Job(T),
    /// Nothing yet: wait for a job to be queued or the phase to end.
    Wait,
    /// The phase is over.
    Over,
}

impl<J> Workers<J> {
    /// A pool over `jobs`, counting `started` workers (the calling thread, when it works too).
    pub(crate) fn new(jobs: J, started: usize) -> Self {
        Workers {
            state: Mutex::new(State { jobs, running: 0, idle: 0, started, stop: false }),
            wake: Condvar::new(),
        }
    }

    /// The state. A poisoned lock is taken anyway: the panic that poisoned it is on its way
    /// to the caller through the stop flag.
    pub(crate) fn lock(&self) -> MutexGuard<'_, State<J>> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Waits for the next job and counts it as running, returning it with the lock still held
    /// (so the caller can decide under it whether to start a worker); `None` when the phase
    /// is over or stopped, after waking every waiter so they leave too.
    pub(crate) fn take<T>(
        &self,
        mut next: impl FnMut(&mut State<J>) -> Next<T>,
    ) -> Option<(T, MutexGuard<'_, State<J>>)> {
        let mut s = self.lock();
        loop {
            if s.stop {
                break;
            }
            match next(&mut s) {
                Next::Job(t) => {
                    s.running += 1;
                    return Some((t, s));
                }
                Next::Over => break,
                Next::Wait => {
                    s.idle += 1;
                    s = self.wake.wait(s).unwrap_or_else(|e| e.into_inner());
                    s.idle -= 1;
                }
            }
        }
        drop(s);
        self.wake.notify_all();
        None
    }

    /// Records a job as done: `record` runs under the lock, after the job stops counting as
    /// running. The robustness tests' bookkeeping panic (`inject`) fires first, while the job
    /// still counts, so the waiting workers can only leave through the stop flag.
    pub(crate) fn done<R>(&self, inject: bool, record: impl FnOnce(&mut State<J>) -> R) -> R {
        let mut s = self.lock();
        if inject {
            panic!("injected by the robustness test, outside a job");
        }
        s.running -= 1;
        record(&mut s)
    }

    /// Wakes one waiting worker.
    pub(crate) fn wake_one(&self) {
        self.wake.notify_one();
    }

    /// Wakes every waiting worker.
    pub(crate) fn wake_all(&self) {
        self.wake.notify_all();
    }

    /// A worker holds this for its whole life (see the module comment).
    pub(crate) fn guard(&self) -> StopOnPanic<'_, J> {
        StopOnPanic(self)
    }

    /// The job lists, once every worker has left. A stop means a panic outside a job, which
    /// the thread scope re-raises first, so it is never seen here.
    pub(crate) fn into_jobs(self) -> J {
        let s = self.state.into_inner().unwrap_or_else(|e| e.into_inner());
        assert!(!s.stop, "a pool stopped on a panic outside a job");
        debug_assert!(s.running == 0, "a pool ended with jobs running");
        s.jobs
    }
}

/// Sets the stop flag when a worker unwinds outside a job, so no other worker waits forever.
pub(crate) struct StopOnPanic<'w, J>(&'w Workers<J>);

impl<J> Drop for StopOnPanic<'_, J> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.lock().stop = true;
            self.0.wake_all();
        }
    }
}

/// Starts a worker on a 64 MiB stack (I5).
pub(crate) fn spawn<'scope>(s: &'scope Scope<'scope, '_>, work: impl FnOnce() + Send + 'scope) {
    std::thread::Builder::new()
        .stack_size(nuni_base::STACK_SIZE)
        .spawn_scoped(s, work)
        .expect("spawning a worker");
}

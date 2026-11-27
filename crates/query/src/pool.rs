//! The worker threads, and fan-outs: the one way work is spread over them.
//!
//! A fan-out is a list of nodes and a function to run for each. Its caller registers it with
//! the pool, and the caller and idle workers claim indices with an atomic counter until none
//! is left. Idle workers take the most recently opened fan-out of the most urgent priority,
//! which finishes inner work first and so unblocks the queries waiting for it. A worker stays
//! with its fan-out until it is exhausted or new work arrives, so claiming an item touches no
//! lock shared by all workers.
//!
//! A worker that blocks inside a query cannot take other work, since that work might need a
//! slot held further down its stack. Instead it wakes a spare worker, so that `threads`
//! workers stay able to run; when the blocked one continues, the surplus spare parks again as
//! soon as it is idle. The number of spares is bounded, and beyond it a worker simply blocks.
//!
//! A fan-out is structured: its caller returns only after every claimed item has finished,
//! including when items panic or are cancelled. No work of a request outlives the request,
//! which is what lets an edit wait for the requests of a revision and then change inputs.

use std::any::Any;
use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use crate::Priority;
use crate::run::Run;
use crate::sync::{self, AtomicU64, AtomicUsize, Condvar, JoinHandle, Mutex, chaos};
use crate::table::NodeId;
use crate::wait::{self, Outcome, Target};

thread_local! {
    /// Whether the current thread is a worker, which a spare can replace while it blocks.
    static WORKER: Cell<bool> = const { Cell::new(false) };
}

/// The workers of an engine. Dropping it stops and joins them.
#[derive(Debug)]
pub(crate) struct Pool {
    shared: Arc<PoolShared>,
    workers: Vec<JoinHandle>,
}

#[derive(Debug)]
pub(crate) struct PoolShared {
    open: Mutex<Open>,
    work: Condvar,
    /// Where spares park while enough workers can run.
    parked: Condvar,
    /// Counts submitted jobs, so that a busy worker notices new work without locking `open`.
    submitted: AtomicU64,
    threads: usize,
    spare_threads: usize,
    chaos: Option<u64>,
    spares: Mutex<Vec<JoinHandle>>,
}

#[derive(Debug, Default)]
struct Open {
    jobs: [Vec<Arc<dyn Job>>; 3],
    shutdown: bool,
    /// Worker threads started, the first `threads` of them at once and spares on demand.
    workers: usize,
    /// Workers blocked inside a query.
    blocked: usize,
    /// Spares waiting in `parked`.
    parked: usize,
    /// Spares told to leave `parked` that have not left yet.
    unparked: usize,
}

impl Open {
    /// Workers that can run work: neither blocked nor parked.
    fn able(&self) -> usize {
        self.workers - self.blocked - self.parked
    }
}

/// Work that idle workers can take part in.
trait Job: Send + Sync + std::fmt::Debug {
    fn priority(&self) -> Priority;
    /// How many items have not been claimed yet.
    fn unclaimed(&self) -> usize;
    /// Claims one item and runs it. Returns false when no item is left.
    fn run_one(&self) -> bool;
}

impl Pool {
    pub(crate) fn new(threads: usize, spare_threads: usize, chaos: Option<u64>) -> Self {
        let shared = Arc::new(PoolShared {
            open: Mutex::new(Open { workers: threads, ..Open::default() }),
            work: Condvar::new(),
            parked: Condvar::new(),
            submitted: AtomicU64::new(0),
            threads,
            spare_threads,
            chaos,
            spares: Mutex::new(Vec::new()),
        });
        let workers = (0..threads).map(|index| shared.start(index)).collect();
        Self { shared, workers }
    }

    pub(crate) fn shared(&self) -> &Arc<PoolShared> {
        &self.shared
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.shared.open.lock().shutdown = true;
        self.shared.work.notify_all();
        self.shared.parked.notify_all();
        for worker in self.workers.drain(..) {
            worker.join();
        }
        let spares = std::mem::take(&mut *self.shared.spares.lock());
        for spare in spares {
            spare.join();
        }
    }
}

impl PoolShared {
    pub(crate) fn threads(&self) -> usize {
        self.threads
    }

    fn start(self: &Arc<Self>, index: usize) -> JoinHandle {
        let shared = Arc::clone(self);
        sync::spawn(format!("tx0-query-{index}"), move || worker(&shared, index))
    }

    fn submit(&self, job: Arc<dyn Job>) {
        let mut open = self.open.lock();
        open.jobs[job.priority().index()].push(job);
        self.submitted.fetch_add(1);
        drop(open);
        self.work.notify_one();
    }

    fn withdraw(&self, job: &Arc<dyn Job>) {
        let mut open = self.open.lock();
        let jobs = &mut open.jobs[job.priority().index()];
        if let Some(position) = jobs.iter().rposition(|j| Arc::ptr_eq(j, job)) {
            jobs.remove(position);
        }
    }

    /// Called before the current thread blocks. If it is a worker, a spare takes its place
    /// until the returned guard is dropped.
    pub(crate) fn blocking(self: &Arc<Self>) -> Blocking<'_> {
        if !WORKER.get() {
            return Blocking(None);
        }
        let mut open = self.open.lock();
        open.blocked += 1;
        if open.able() < self.threads {
            if open.parked > 0 {
                open.parked -= 1;
                open.unparked += 1;
                drop(open);
                self.parked.notify_one();
            } else if open.workers < self.threads + self.spare_threads {
                let index = open.workers;
                open.workers += 1;
                drop(open);
                let spare = self.start(index);
                self.spares.lock().push(spare);
            }
        }
        Blocking(Some(self))
    }
}

/// A worker that is blocked. Dropping it counts the worker as able to run again.
pub(crate) struct Blocking<'a>(Option<&'a PoolShared>);

impl Drop for Blocking<'_> {
    fn drop(&mut self) {
        if let Some(pool) = self.0 {
            pool.open.lock().blocked -= 1;
        }
    }
}

impl Open {
    /// The most recent job with unclaimed items in the most urgent class this worker serves.
    fn pick(&self, background: bool) -> Option<Arc<dyn Job>> {
        let classes = if background { &Priority::ALL[..] } else { &Priority::ALL[..2] };
        classes
            .iter()
            .find_map(|class| self.jobs[class.index()].iter().rev().find(|job| job.unclaimed() > 0).cloned())
    }
}

fn worker(shared: &PoolShared, index: usize) {
    WORKER.set(true);
    let _chaos = shared.chaos.map(|seed| chaos::enable(chaos::derive(seed, index as u64)));
    // With two or more workers, the first one stays free of background work.
    let background = index > 0 || shared.threads == 1;
    let spare = index >= shared.threads;
    loop {
        let (job, submitted) = {
            let mut open = shared.open.lock();
            loop {
                if open.shutdown {
                    return;
                }
                if spare && open.able() > shared.threads {
                    if open.pick(true).is_some() {
                        // The wakeup may have been meant for work; another worker takes it.
                        shared.work.notify_one();
                    }
                    open.parked += 1;
                    while open.unparked == 0 && !open.shutdown {
                        open = shared.parked.wait(open);
                    }
                    if open.shutdown {
                        return;
                    }
                    open.unparked -= 1;
                    continue;
                }
                if let Some(job) = open.pick(background) {
                    break (job, shared.submitted.load());
                }
                if open.pick(true).is_some() {
                    // Background work this worker does not take: the wakeup was meant for
                    // another one.
                    shared.work.notify_one();
                }
                open = shared.work.wait(open);
            }
        };
        if job.unclaimed() > 1 {
            shared.work.notify_one();
        }
        while job.run_one() && shared.submitted.load() == submitted {}
    }
}

/// What running an item gave: its value, or the payload it unwound with.
type ItemResult<R> = Result<R, Box<dyn Any + Send>>;

/// Items of one fan-out. See the module documentation.
pub(crate) struct FanOut<R, F> {
    run: Arc<Run>,
    nodes: Vec<NodeId>,
    item: F,
    next: AtomicUsize,
    /// One slot per item, so that finishing an item contends with nothing.
    results: Box<[Mutex<Option<ItemResult<R>>>]>,
    /// The lowest index of an item that has failed so far, or `usize::MAX`. Items above it
    /// are skipped; items below it always run, so the lowest failure is found whatever the
    /// schedule.
    first_failure: AtomicUsize,
    done: AtomicUsize,
    finished: Mutex<()>,
    all_done: Condvar,
}

impl<R, F> std::fmt::Debug for FanOut<R, F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FanOut").field("items", &self.nodes.len()).finish_non_exhaustive()
    }
}

impl<R, F> FanOut<R, F>
where
    R: Send + 'static,
    F: Fn(&Arc<Run>, NodeId) -> R + Send + Sync + 'static,
{
    /// Runs `item` for every node and returns the results in node order, or the unwinding of
    /// the failed item with the lowest index. The calling thread claims items itself when
    /// `inline`.
    ///
    /// The lowest failed index does not depend on scheduling: an item is skipped only when an
    /// item before it has failed, so every item before the lowest failure runs to its end.
    pub(crate) fn run(
        run: &Arc<Run>,
        nodes: Vec<NodeId>,
        item: F,
        inline: bool,
    ) -> Result<Vec<R>, Box<dyn Any + Send>> {
        let len = nodes.len();
        let fan_out = Arc::new(Self {
            run: Arc::clone(run),
            nodes,
            item,
            next: AtomicUsize::new(0),
            results: (0..len).map(|_| Mutex::new(None)).collect(),
            first_failure: AtomicUsize::new(usize::MAX),
            done: AtomicUsize::new(0),
            finished: Mutex::new(()),
            all_done: Condvar::new(),
        });
        let pool = &run.ws.engine.pool;
        let job: Arc<dyn Job> = Arc::clone(&fan_out) as Arc<dyn Job>;
        pool.submit(Arc::clone(&job));
        if inline {
            while fan_out.run_one() {}
            pool.withdraw(&job);
        }
        fan_out.wait(inline);
        if !inline {
            pool.withdraw(&job);
        }
        let mut values = Vec::with_capacity(len);
        for result in &fan_out.results {
            match result.lock().take() {
                Some(Ok(value)) => values.push(value),
                Some(Err(payload)) => return Err(payload),
                None => unreachable!("items are skipped only after one before them failed"),
            }
        }
        Ok(values)
    }

    /// Waits until every item has finished. A caller that works on the fan-out itself may
    /// hold slots that the items wait for, so it takes part in cycle detection.
    fn wait(self: &Arc<Self>, detect_cycles: bool) {
        let len = self.nodes.len();
        if self.done.load() == len {
            return;
        }
        let registered = detect_cycles.then(|| {
            let (registered, cycle) = self.run.ws.engine.waits.block(Target::FanOut(self.id()));
            if let Some(cycle) = cycle {
                // Failing one wait on the cycle with the report unblocks the cycle: the failure
                // travels back through the items of this fan-out, after they have finished.
                cycle.latch.set(Outcome::Panicked(self.run.cycle_report(cycle.nodes).into()));
            }
            registered
        });
        let _blocking = self.run.ws.engine.pool.blocking();
        let mut finished = self.finished.lock();
        while self.done.load() < len {
            finished = self.all_done.wait(finished);
        }
        drop(finished);
        drop(registered);
    }

    /// Identifies the fan-out to the cycle search while one of its items runs.
    fn id(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }

    fn finish_item(&self) {
        if self.done.fetch_add(1) + 1 == self.nodes.len() {
            let _finished = self.finished.lock();
            self.all_done.notify_all();
        }
    }
}

impl<R, F> Job for FanOut<R, F>
where
    R: Send + 'static,
    F: Fn(&Arc<Run>, NodeId) -> R + Send + Sync + 'static,
{
    fn priority(&self) -> Priority {
        self.run.priority
    }

    fn unclaimed(&self) -> usize {
        self.nodes.len().saturating_sub(self.next.load())
    }

    fn run_one(&self) -> bool {
        let index = self.next.fetch_add(1);
        if index >= self.nodes.len() {
            return false;
        }
        // Comparing with the index, not with "anything failed", matters: a thread may claim an
        // index and be preempted while a later item fails, and the earlier item must still run.
        if self.first_failure.load() > index {
            let node = self.nodes[index];
            let result = panic::catch_unwind(AssertUnwindSafe(|| {
                let _item = wait::run_item(self.id(), node);
                (self.item)(&self.run, node)
            }));
            if result.is_err() {
                self.first_failure.fetch_min(index);
            }
            *self.results[index].lock() = Some(result);
        }
        self.finish_item();
        true
    }
}

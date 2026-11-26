//! The worker threads, and fan-outs: the one way work is spread over them.
//!
//! A fan-out is a list of nodes and a function to run for each. Its caller registers it with
//! the pool, and the caller and idle workers claim indices with an atomic counter until none
//! is left. Idle workers take the most recently opened fan-out of the most urgent priority,
//! which finishes inner work first and so unblocks the queries waiting for it.
//!
//! A fan-out is structured: its caller returns only after every claimed item has finished,
//! including when items panic or are cancelled. No work of a request outlives the request,
//! which is what lets an edit wait for the requests of a revision and then change inputs.

use std::any::Any;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::thread::ThreadId;

use crate::run::Run;
use crate::sync::{self, AtomicUsize, Condvar, JoinHandle, Mutex, chaos};
use crate::table::NodeId;
use crate::wait::{self, Outcome, Target};
use crate::{Priority, wait::Running};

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
    threads: usize,
}

#[derive(Debug, Default)]
struct Open {
    jobs: [Vec<Arc<dyn Job>>; 3],
    shutdown: bool,
}

/// Work that idle workers can take part in.
trait Job: Send + Sync + std::fmt::Debug {
    fn priority(&self) -> Priority;
    /// Whether some items have not been claimed yet.
    fn has_unclaimed(&self) -> bool;
    /// Claims one item and runs it. Returns false when no item is left.
    fn run_one(&self) -> bool;
}

impl Pool {
    pub(crate) fn new(threads: usize, chaos: Option<u64>) -> Self {
        let shared = Arc::new(PoolShared { open: Mutex::default(), work: Condvar::new(), threads });
        let workers = (0..threads)
            .map(|index| {
                let shared = Arc::clone(&shared);
                sync::spawn(format!("tx0-query-{index}"), move || worker(&shared, index, chaos))
            })
            .collect();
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
        for worker in self.workers.drain(..) {
            worker.join();
        }
    }
}

impl PoolShared {
    pub(crate) fn threads(&self) -> usize {
        self.threads
    }

    fn submit(&self, job: Arc<dyn Job>) {
        self.open.lock().jobs[job.priority().index()].push(job);
        self.work.notify_one();
    }

    fn withdraw(&self, job: &Arc<dyn Job>) {
        let mut open = self.open.lock();
        let jobs = &mut open.jobs[job.priority().index()];
        if let Some(position) = jobs.iter().rposition(|j| Arc::ptr_eq(j, job)) {
            jobs.remove(position);
        }
    }
}

impl Open {
    /// The most recent job with unclaimed items in the most urgent class this worker serves.
    fn pick(&self, background: bool) -> Option<Arc<dyn Job>> {
        let classes = if background { &Priority::ALL[..] } else { &Priority::ALL[..2] };
        classes
            .iter()
            .find_map(|class| self.jobs[class.index()].iter().rev().find(|job| job.has_unclaimed()).cloned())
    }
}

fn worker(shared: &PoolShared, index: usize, chaos_seed: Option<u64>) {
    let _chaos = chaos_seed.map(|seed| chaos::enable(chaos::derive(seed, index as u64)));
    // With two or more workers, the first one stays free of background work.
    let background = index > 0 || shared.threads == 1;
    loop {
        let job = {
            let mut open = shared.open.lock();
            loop {
                if open.shutdown {
                    return;
                }
                if let Some(job) = open.pick(background) {
                    break job;
                }
                if open.pick(true).is_some() {
                    // Background work this worker does not take: the wakeup was meant for
                    // another one.
                    shared.work.notify_one();
                }
                open = shared.work.wait(open);
            }
        };
        if job.run_one() && job.has_unclaimed() {
            shared.work.notify_one();
        }
    }
}

/// Items of one fan-out. See the module documentation.
pub(crate) struct FanOut<R, F> {
    run: Arc<Run>,
    nodes: Vec<NodeId>,
    item: F,
    next: AtomicUsize,
    state: Mutex<State<R>>,
    finished: Condvar,
}

struct State<R> {
    results: Vec<Option<R>>,
    done: usize,
    running: Vec<(ThreadId, usize)>,
    /// The unwinding of the failed item with the lowest index.
    failure: Option<(usize, Box<dyn Any + Send>)>,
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
            state: Mutex::new(State {
                results: (0..len).map(|_| None).collect(),
                done: 0,
                running: Vec::new(),
                failure: None,
            }),
            finished: Condvar::new(),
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
        let mut state = fan_out.state.lock();
        if let Some((_, payload)) = state.failure.take() {
            return Err(payload);
        }
        Ok(state.results.iter_mut().map(|r| r.take().expect("every item finished")).collect())
    }

    /// Waits until every item has finished. A caller that works on the fan-out itself may
    /// hold slots that the items wait for, so it takes part in cycle detection.
    fn wait(self: &Arc<Self>, detect_cycles: bool) {
        let len = self.nodes.len();
        if self.state.lock().done == len {
            return;
        }
        let registered = detect_cycles.then(|| {
            let (registered, cycle) =
                self.run.ws.engine.waits.block(Target::FanOut(Arc::clone(self) as Arc<dyn Running>));
            if let Some(path) = cycle {
                // The items of this fan-out wait for slots this thread holds. Releasing them
                // with the report lets the items fail, and the report reaches the caller
                // through them, after they have finished.
                wait::release_held(&Outcome::Panicked(self.run.cycle_report(path).into()));
            }
            registered
        });
        let mut state = self.state.lock();
        while state.done < len {
            state = self.finished.wait(state);
        }
        drop(state);
        drop(registered);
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

    fn has_unclaimed(&self) -> bool {
        self.next.load() < self.nodes.len()
    }

    fn run_one(&self) -> bool {
        let index = self.next.fetch_add(1);
        if index >= self.nodes.len() {
            return false;
        }
        let me = wait::me();
        {
            let mut state = self.state.lock();
            if state.failure.is_some() {
                state.done += 1;
                drop(state);
                self.finished.notify_all();
                return true;
            }
            state.running.push((me, index));
        }
        let result = panic::catch_unwind(AssertUnwindSafe(|| (self.item)(&self.run, self.nodes[index])));
        let mut state = self.state.lock();
        state.running.retain(|(thread, _)| *thread != me);
        match result {
            Ok(value) => state.results[index] = Some(value),
            Err(payload) => {
                if state.failure.as_ref().is_none_or(|(failed, _)| index < *failed) {
                    state.failure = Some((index, payload));
                }
            }
        }
        state.done += 1;
        drop(state);
        self.finished.notify_all();
        true
    }
}

impl<R, F> Running for FanOut<R, F>
where
    R: Send + 'static,
    F: Fn(&Arc<Run>, NodeId) -> R + Send + Sync + 'static,
{
    fn running(&self) -> Vec<(ThreadId, NodeId)> {
        self.state.lock().running.iter().map(|&(thread, index)| (thread, self.nodes[index])).collect()
    }
}

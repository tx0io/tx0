//! A model checker for the synchronization of the engine.
//!
//! [`check`] runs a scenario many times. Within one execution, the threads it starts through
//! the facade run one at a time, and before each synchronization operation the scheduler
//! decides which thread continues. Executions explore these decisions depth first with a bound
//! on preemptions, that is on switches away from a thread that could have continued, as CHESS
//! does: most concurrency bugs need only a few preemptions to show.
//!
//! Since only one thread runs at a time and the engine uses only sequentially consistent
//! operations, every behaviour seen here is one the real program can show. Waiting on a
//! condition variable is modelled without spurious wakeups; which waiter a notification of
//! one wakes is a decision like any other.
//!
//! For scenarios too large for that, [`sample`] runs random schedules instead.
//!
//! A deadlock, a panic in any thread or an execution that does not finish fails the check.
//! The failure names the schedule, which [`replay`] runs again.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use tx0_testkit::Rng;

/// Scheduling points in one execution before it counts as not finishing.
const MAX_STEPS: usize = 200_000;

thread_local! {
    static CURRENT: RefCell<Option<(Arc<Execution>, usize)>> = const { RefCell::new(None) };
}

pub(crate) type ThreadIndex = usize;

/// What a thread registered with an execution runs.
pub(super) type ThreadMain = Box<dyn FnOnce() + Send>;

/// The payload with which threads of an execution that already failed unwind.
struct Abort;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Runnable,
    Locking(usize),
    Waiting(usize),
    Joining(ThreadIndex),
    Finished,
}

/// A choice between more than one runnable thread.
#[derive(Clone, Debug)]
struct Decision {
    options: Vec<ThreadIndex>,
    /// The thread that was running, if it could have continued.
    current: Option<ThreadIndex>,
    chosen: ThreadIndex,
    preemptions: usize,
}

struct State {
    threads: Vec<Status>,
    running: ThreadIndex,
    owners: Vec<Option<ThreadIndex>>,
    replay: Vec<ThreadIndex>,
    /// Chooses beyond the replayed decisions at random instead of continuing the running
    /// thread.
    random: Option<Rng>,
    decisions: Vec<Decision>,
    preemptions: usize,
    steps: usize,
    failure: Option<String>,
}

struct Execution {
    state: Mutex<State>,
    turn: Condvar,
}

impl Execution {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn fail(&self, state: &mut State, message: String) {
        state.failure.get_or_insert(message);
        self.turn.notify_all();
    }

    /// Picks the thread that runs next and records the decision.
    fn schedule(&self, state: &mut State, me: ThreadIndex) -> Option<ThreadIndex> {
        let options: Vec<ThreadIndex> =
            (0..state.threads.len()).filter(|&t| state.threads[t] == Status::Runnable).collect();
        let current = options.contains(&me).then_some(me);
        state.steps += 1;
        if state.steps > MAX_STEPS {
            self.fail(state, "the execution does not finish".into());
            return None;
        }
        if options.is_empty() {
            if state.threads.iter().any(|s| *s != Status::Finished) {
                let message = format!("deadlock: {:?}", state.threads);
                self.fail(state, message);
            }
            return None;
        }
        self.decide(state, options, current)
    }

    /// Chooses one of `options`, which is a decision of the search if there is more than one.
    /// Choosing anything but `current` is a preemption.
    fn decide(
        &self,
        state: &mut State,
        options: Vec<ThreadIndex>,
        current: Option<ThreadIndex>,
    ) -> Option<ThreadIndex> {
        if let [only] = options[..] {
            return Some(only);
        }
        let position = state.decisions.len();
        let default = match &mut state.random {
            Some(rng) => *rng.pick(&options),
            None => current.unwrap_or(options[0]),
        };
        let chosen = state.replay.get(position).copied().unwrap_or(default);
        if !options.contains(&chosen) {
            self.fail(state, format!("the scenario is not deterministic at decision {position}"));
            return None;
        }
        let preemptions = state.preemptions;
        state.decisions.push(Decision { options, current, chosen, preemptions });
        if current.is_some_and(|c| c != chosen) {
            state.preemptions += 1;
        }
        Some(chosen)
    }

    /// Hands the turn to `next` and waits until it comes back to `me`.
    fn hand_over<'a>(
        &'a self,
        mut state: MutexGuard<'a, State>,
        me: ThreadIndex,
        next: ThreadIndex,
    ) -> MutexGuard<'a, State> {
        if next != me {
            state.running = next;
            self.turn.notify_all();
        }
        self.wait_turn(state, me)
    }

    fn wait_turn<'a>(&'a self, mut state: MutexGuard<'a, State>, me: ThreadIndex) -> MutexGuard<'a, State> {
        while state.running != me && state.failure.is_none() {
            state = self.turn.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
        if state.failure.is_some() {
            drop(state);
            panic::resume_unwind(Box::new(Abort));
        }
        state
    }

    /// Blocks `me`, whose status says what it waits for, until another thread wakes it.
    fn block<'a>(&'a self, mut state: MutexGuard<'a, State>, me: ThreadIndex) -> MutexGuard<'a, State> {
        match self.schedule(&mut state, me) {
            Some(next) => self.hand_over(state, me, next),
            None => self.wait_turn(state, me),
        }
    }

    fn acquire<'a>(
        &'a self,
        mut state: MutexGuard<'a, State>,
        me: ThreadIndex,
        object: usize,
    ) -> MutexGuard<'a, State> {
        while state.owners[object].is_some() {
            state.threads[me] = Status::Locking(object);
            state = self.block(state, me);
        }
        state.owners[object] = Some(me);
        state
    }

    fn wake(state: &mut State, waiting: Status) {
        for status in &mut state.threads {
            if *status == waiting {
                *status = Status::Runnable;
            }
        }
    }

    fn finish(&self, me: ThreadIndex) {
        let mut state = self.lock();
        state.threads[me] = Status::Finished;
        Self::wake(&mut state, Status::Joining(me));
        if let Some(next) = self.schedule(&mut state, me) {
            state.running = next;
        }
        self.turn.notify_all();
    }
}

/// Runs `f` with the execution and thread index of the current thread, if it belongs to one.
/// Threads of a failed execution that are already unwinding are left alone, so that cleanup
/// on the way out cannot panic twice.
fn with_current<R>(f: impl FnOnce(&Execution, ThreadIndex) -> R) -> Option<R> {
    let current = CURRENT.with(|c| c.borrow().clone())?;
    let (execution, me) = current;
    if thread::panicking() && execution.lock().failure.is_some() {
        return None;
    }
    Some(f(&execution, me))
}

pub(crate) fn active() -> bool {
    CURRENT.with(|c| c.borrow().is_some())
}

/// A scheduling point. Returns whether the model handled it.
pub(super) fn switch() -> bool {
    with_current(|execution, me| {
        let mut state = execution.lock();
        if let Some(next) = execution.schedule(&mut state, me) {
            drop(execution.hand_over(state, me, next));
        }
    })
    .is_some()
}

/// The model identity of a mutex or condition variable created inside an execution.
#[derive(Debug)]
pub(crate) struct Object(Option<usize>);

impl Default for Object {
    fn default() -> Self {
        Self::new()
    }
}

impl Object {
    pub(crate) fn new() -> Self {
        Self(with_current(|execution, _| {
            let mut state = execution.lock();
            state.owners.push(None);
            state.owners.len() - 1
        }))
    }

    pub(super) fn acquire(&self) {
        let Some(object) = self.0 else { return };
        with_current(|execution, me| drop(execution.acquire(execution.lock(), me, object)));
    }

    pub(super) fn release(&self) {
        let Some(object) = self.0 else { return };
        CURRENT.with(|c| {
            if let Some((execution, _)) = &*c.borrow() {
                let mut state = execution.lock();
                state.owners[object] = None;
                Execution::wake(&mut state, Status::Locking(object));
            }
        });
    }

    /// Releases `mutex`, waits for a notification of this condition variable and acquires
    /// `mutex` again.
    pub(super) fn wait(&self, mutex: &Object) {
        let (Some(condvar), Some(mutex)) = (self.0, mutex.0) else { return };
        with_current(|execution, me| {
            let mut state = execution.lock();
            state.owners[mutex] = None;
            Execution::wake(&mut state, Status::Locking(mutex));
            state.threads[me] = Status::Waiting(condvar);
            let state = execution.block(state, me);
            drop(execution.acquire(state, me, mutex));
        });
    }

    pub(super) fn notify_all(&self) {
        let Some(condvar) = self.0 else { return };
        with_current(|execution, _| Execution::wake(&mut execution.lock(), Status::Waiting(condvar)));
    }

    /// Wakes one waiter. Which one is a decision of the search, since code that is correct
    /// only when the right thread wakes up is the bug to find.
    pub(super) fn notify_one(&self) {
        let Some(condvar) = self.0 else { return };
        with_current(|execution, _| {
            let mut state = execution.lock();
            let waiting = Status::Waiting(condvar);
            let waiters: Vec<ThreadIndex> =
                (0..state.threads.len()).filter(|&t| state.threads[t] == waiting).collect();
            if !waiters.is_empty()
                && let Some(chosen) = execution.decide(&mut state, waiters, None)
            {
                state.threads[chosen] = Status::Runnable;
            }
        });
    }
}

/// Registers a new thread with the current execution. Returns the closure to run on it, or
/// gives `run` back when no execution is active.
pub(super) fn spawn<F: FnOnce() + Send + 'static>(run: F) -> Result<(ThreadIndex, ThreadMain), F> {
    let Some((execution, _)) = CURRENT.with(|c| c.borrow().clone()) else { return Err(run) };
    let index = {
        let mut state = execution.lock();
        state.threads.push(Status::Runnable);
        state.threads.len() - 1
    };
    Ok((index, Box::new(move || thread_main(&execution, index, run))))
}

pub(super) fn join(index: ThreadIndex) {
    with_current(|execution, me| {
        let mut state = execution.lock();
        while state.threads[index] != Status::Finished {
            state.threads[me] = Status::Joining(index);
            state = execution.block(state, me);
        }
    });
}

fn thread_main(execution: &Arc<Execution>, me: ThreadIndex, run: impl FnOnce()) {
    CURRENT.with(|c| *c.borrow_mut() = Some((Arc::clone(execution), me)));
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        drop(execution.wait_turn(execution.lock(), me));
        run();
    }));
    if let Err(payload) = result
        && !payload.is::<Abort>()
    {
        let mut state = execution.lock();
        let message = format!("thread {me} panicked: {}", panic_message(payload.as_ref()));
        execution.fail(&mut state, message);
    }
    execution.finish(me);
    CURRENT.with(|c| *c.borrow_mut() = None);
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("?")
}

struct Outcome {
    decisions: Vec<Decision>,
    failure: Option<String>,
}

fn execute(replay: &[ThreadIndex], random: Option<Rng>, scenario: &Arc<dyn Fn() + Send + Sync>) -> Outcome {
    let execution = Arc::new(Execution {
        state: Mutex::new(State {
            threads: vec![Status::Runnable],
            running: 0,
            owners: Vec::new(),
            replay: replay.to_vec(),
            random,
            decisions: Vec::new(),
            preemptions: 0,
            steps: 0,
            failure: None,
        }),
        turn: Condvar::new(),
    });
    let main = {
        let execution = Arc::clone(&execution);
        let scenario = Arc::clone(scenario);
        thread::spawn(move || thread_main(&execution, 0, || scenario()))
    };
    let mut state = execution.lock();
    while state.threads.iter().any(|s| *s != Status::Finished) {
        state = execution.turn.wait(state).unwrap_or_else(PoisonError::into_inner);
    }
    let outcome = Outcome { decisions: state.decisions.clone(), failure: state.failure.clone() };
    drop(state);
    let _ = main.join();
    outcome
}

fn format_schedule(decisions: &[Decision]) -> String {
    let mut out = String::new();
    for (i, decision) in decisions.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        let _ = write!(out, "{}", decision.chosen);
    }
    out
}

/// A decision of the depth-first search, with the options already explored.
struct Branch {
    decision: Decision,
    tried: Vec<ThreadIndex>,
}

/// Explores the interleavings of `scenario` with at most `preemptions` preemptions each and
/// returns the number of executions.
///
/// # Panics
///
/// On the first failing execution, with its schedule.
pub(crate) fn check(preemptions: usize, scenario: impl Fn() + Send + Sync + 'static) -> usize {
    let scenario: Arc<dyn Fn() + Send + Sync> = Arc::new(scenario);
    let mut stack: Vec<Branch> = Vec::new();
    let mut executions = 0;
    loop {
        let replay: Vec<ThreadIndex> = stack.iter().map(|b| b.decision.chosen).collect();
        let outcome = execute(&replay, None, &scenario);
        executions += 1;
        if let Some(failure) = outcome.failure {
            panic!("{failure}\nschedule: {}", format_schedule(&outcome.decisions));
        }
        for decision in outcome.decisions.into_iter().skip(stack.len()) {
            stack.push(Branch { tried: vec![decision.chosen], decision });
        }
        loop {
            let Some(top) = stack.last_mut() else { return executions };
            let next = top.decision.options.iter().copied().find(|&option| {
                let preempts = top.decision.current.is_some_and(|c| c != option);
                !top.tried.contains(&option)
                    && top.decision.preemptions + usize::from(preempts) <= preemptions
            });
            if let Some(option) = next {
                top.tried.push(option);
                top.decision.chosen = option;
                break;
            }
            stack.pop();
        }
    }
}

/// Runs `scenario` with `executions` random schedules, for scenarios too large to explore
/// exhaustively. Every decision is uniform among the threads that can run.
///
/// # Panics
///
/// On the first failing execution, with its schedule.
pub(crate) fn sample(executions: u64, scenario: impl Fn() + Send + Sync + 'static) {
    let scenario: Arc<dyn Fn() + Send + Sync> = Arc::new(scenario);
    for seed in 0..executions {
        let outcome = execute(&[], Some(Rng::new(seed)), &scenario);
        if let Some(failure) = outcome.failure {
            panic!("{failure}\nschedule: {}", format_schedule(&outcome.decisions));
        }
    }
}

/// Runs `scenario` once with the schedule printed by a failing [`check`].
///
/// # Panics
///
/// If the execution fails, or if `schedule` is malformed.
pub(crate) fn replay(schedule: &str, scenario: impl Fn() + Send + Sync + 'static) {
    let replay: Vec<ThreadIndex> =
        schedule.split('.').filter(|s| !s.is_empty()).map(|s| s.parse().expect("thread index")).collect();
    let scenario: Arc<dyn Fn() + Send + Sync> = Arc::new(scenario);
    if let Some(failure) = execute(&replay, None, &scenario).failure {
        panic!("{failure}");
    }
}

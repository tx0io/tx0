//! The budgets of work, memory and time one file may take, enforced from inside long
//! computations.
//!
//! Every analysis that can grow faster than its input has an explicit bound of its own: the
//! paths it keeps apart, the rounds of a fixpoint, the depth of a recursion. This crate is
//! the backstop behind them. The checker runs the analysis of each file in a [`scope`].
//! Long loops count their work with [`step`] (or [`check`] for one unit), which costs a
//! thread-local counter on most calls; every [`EVERY`] units it compares the work and the
//! memory the thread has allocated since the scope began with their budgets, and the time
//! with the deadline.
//!
//! Work and memory are counted, not measured, so for a given input and build they run out
//! at the same point on every machine and under any load: what the checker reports does
//! not depend on where it runs. The deadline is the last resort behind them, for work that
//! no counter sees; its note says it was the time.
//!
//! Past a budget, [`step`] unwinds with an [`Exceeded`] payload, which the checker catches
//! and turns into a note that the file was skipped. Code that catches panics of its own,
//! such as the guard around each rule, lets an [`Exceeded`] pass on ([`is_exceeded`]).
//! Outside a scope nothing unwinds, so libraries and tests that set no budget behave as
//! before.

use std::any::Any;
use std::cell::Cell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Units of work one file may take: nodes and tokens walked in its tree, block visits and
/// instructions of the solvers, rounds of the fixpoints. Far more than any real file needs.
pub const FILE_STEPS: u64 = 1 << 34;

/// Bytes one file may have allocated and not freed at any point, as the allocator of the
/// command line counts them ([`set_meter`]).
pub const FILE_MEMORY: u64 = 2 << 30;

/// Units of optional work one file may take: analyses that only add findings and can be
/// left out without making others wrong, such as the search for slow regular expressions,
/// which counts the steps of its matcher here ([`optional`]).
pub const FILE_OPTIONAL: u64 = 1_000_000_000;

/// How long the analysis of one file may take: hundreds of times what the largest real
/// files take. `TX0_FILE_TIME_LIMIT` (seconds) overrides it.
pub const FILE_TIME: Duration = Duration::from_secs(120);

/// Units of work between two comparisons with the budgets.
pub const EVERY: u32 = 1 << 10;

/// The payload a computation unwinds with when it has used up a budget, naming it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exceeded(pub String);

/// The budgets of one scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub steps: u64,
    pub optional: u64,
    pub memory: u64,
    pub time: Duration,
}

impl Default for Limits {
    /// The budgets of one file: [`FILE_STEPS`], [`FILE_MEMORY`] and [`file_time`].
    fn default() -> Self {
        Self { steps: FILE_STEPS, optional: FILE_OPTIONAL, memory: FILE_MEMORY, time: file_time() }
    }
}

#[derive(Clone, Copy)]
struct Active {
    limits: Limits,
    steps: u64,
    optional: u64,
    memory_at_start: i64,
    /// The most bytes held at a comparison so far.
    peak: u64,
    /// Of `steps`, those counted within [`aside`], and whether one is running.
    aside: u64,
    in_aside: bool,
    deadline: Option<Instant>,
}

thread_local! {
    static ACTIVE: Cell<Option<Active>> = const { Cell::new(None) };
    static COUNTDOWN: Cell<u32> = const { Cell::new(EVERY) };
}

static METER: OnceLock<fn() -> i64> = OnceLock::new();

/// Sets how the memory of the current thread is counted: the bytes it has allocated and not
/// freed, as the allocator of the program counts them; only its change within a scope
/// counts. Without a meter, memory is not budgeted.
pub fn set_meter(meter: fn() -> i64) {
    let _ = METER.set(meter);
}

fn memory() -> i64 {
    METER.get().map_or(0, |meter| meter())
}

/// The time budget of one file: [`FILE_TIME`], or what `TX0_FILE_TIME_LIMIT` says.
#[must_use]
pub fn file_time() -> Duration {
    static LIMIT: OnceLock<Duration> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        std::env::var("TX0_FILE_TIME_LIMIT")
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s > 0.0)
            .map_or(FILE_TIME, Duration::from_secs_f64)
    })
}

/// Runs `f` with the budgets of one file ([`Limits::default`]).
pub fn scope<R>(f: impl FnOnce() -> R) -> R {
    scope_with(Limits::default(), f)
}

/// Runs `f` with `limits` on this thread, and restores the scope that was there before,
/// also when `f` unwinds. A scope inside another counts on in the outer one: it starts
/// nothing over.
pub fn scope_with<R>(limits: Limits, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Active>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.with(|a| a.set(self.0));
        }
    }
    let outer = ACTIVE.with(Cell::get);
    if outer.is_some() {
        return f();
    }
    let _restore = Restore(None);
    let active = Active {
        limits,
        steps: 0,
        optional: 0,
        memory_at_start: memory(),
        peak: 0,
        aside: 0,
        in_aside: false,
        deadline: Instant::now().checked_add(limits.time),
    };
    ACTIVE.with(|a| a.set(Some(active)));
    COUNTDOWN.with(|c| c.set(EVERY));
    f()
}

/// [`step`] of one unit.
#[inline]
pub fn check() {
    step(1);
}

/// Counts `units` of work, and unwinds with [`Exceeded`] if the current [`scope`] is past a
/// budget. Cheap enough for the body of a loop: it compares on every [`EVERY`]th unit.
#[inline]
pub fn step(units: u32) {
    let due = COUNTDOWN.with(|c| {
        let left = c.get();
        if units < left {
            c.set(left - units);
            None
        } else {
            c.set(EVERY);
            Some(u64::from(EVERY - left) + u64::from(units))
        }
    });
    if let Some(units) = due {
        compare(units);
    }
}

/// Whether `units` more of optional work fit the allowance of the current scope
/// ([`FILE_OPTIONAL`]), and if so counts them. Past it, the caller leaves the work out,
/// at the same point for a given input on every machine. Outside a scope, always true.
#[must_use]
pub fn optional(units: u64) -> bool {
    ACTIVE.with(|a| match a.get() {
        None => true,
        Some(mut active) => {
            let fits = active.optional.saturating_add(units) <= active.limits.optional;
            if fits {
                active.optional += units;
                a.set(Some(active));
            }
            fits
        }
    })
}

/// The work counted in the current scope so far.
#[must_use]
pub fn spent() -> u64 {
    let pending = u64::from(EVERY - COUNTDOWN.with(Cell::get));
    ACTIVE.with(Cell::get).map_or(0, |a| a.steps + pending)
}

/// Runs `f`, whose work counts against the budgets of the current scope like any other, but
/// is also noted apart ([`spent_aside`]): work whose amount depends on what other threads
/// did before, such as filling a cache that the files of a check share, so that the rest of
/// the work of a scope does not. Within another `aside`, it only runs `f`.
pub fn aside<R>(f: impl FnOnce() -> R) -> R {
    struct Leave(u64);
    impl Drop for Leave {
        fn drop(&mut self) {
            let pending = u64::from(EVERY - COUNTDOWN.with(Cell::get));
            ACTIVE.with(|a| {
                if let Some(mut active) = a.get() {
                    active.aside += (active.steps + pending).saturating_sub(self.0);
                    active.in_aside = false;
                    a.set(Some(active));
                }
            });
        }
    }
    let Some(mut active) = ACTIVE.with(Cell::get).filter(|a| !a.in_aside) else { return f() };
    active.in_aside = true;
    ACTIVE.with(|a| a.set(Some(active)));
    let _leave = Leave(spent());
    f()
}

/// The work of the current scope counted within [`aside`] so far.
#[must_use]
pub fn spent_aside() -> u64 {
    ACTIVE.with(Cell::get).map_or(0, |a| a.aside)
}

/// The most bytes the current scope has held: the largest of the amounts seen at the
/// comparisons with the budget so far (every [`EVERY`] units) and now. Zero outside a scope
/// or without a meter.
#[must_use]
pub fn held_peak() -> u64 {
    ACTIVE.with(Cell::get).map_or(0, |a| {
        let now = u64::try_from(memory().saturating_sub(a.memory_at_start)).unwrap_or(0);
        a.peak.max(now)
    })
}

#[cold]
fn compare(units: u64) {
    let Some(mut active) = ACTIVE.with(Cell::get) else { return };
    active.steps += units;
    let held = memory().saturating_sub(active.memory_at_start);
    active.peak = active.peak.max(u64::try_from(held).unwrap_or(0));
    ACTIVE.with(|a| a.set(Some(active)));
    let limits = active.limits;
    if active.steps > limits.steps {
        exceed(format!("the analysis exceeded its budget of {} steps", limits.steps));
    }
    if u64::try_from(held).is_ok_and(|held| held > limits.memory) {
        exceed(format!("the analysis exceeded its budget of {} MiB of memory", limits.memory >> 20));
    }
    if active.deadline.is_some_and(|d| Instant::now() >= d) {
        exceed(format!("the analysis exceeded the time limit of {} s", limits.time.as_secs()));
    }
}

/// Unwinds with [`Exceeded`] for `budget`, without the message a panic prints.
pub fn exceed(budget: String) -> ! {
    std::panic::resume_unwind(Box::new(Exceeded(budget)))
}

/// Whether the payload of an unwinding is an [`Exceeded`], which code that catches panics
/// passes on with [`std::panic::resume_unwind`].
#[must_use]
pub fn is_exceeded(payload: &(dyn Any + Send)) -> bool {
    payload.is::<Exceeded>()
}

/// The budget named by the payload of an unwinding, if it is an [`Exceeded`].
#[must_use]
pub fn exceeded(payload: &(dyn Any + Send)) -> Option<&str> {
    payload.downcast_ref::<Exceeded>().map(|e| e.0.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    fn limits(steps: u64, time: Duration) -> Limits {
        Limits { steps, optional: 10, memory: u64::MAX, time }
    }

    #[test]
    fn work_aside_is_counted_and_noted_apart() {
        aside(|| step(5));
        assert_eq!(spent_aside(), 0, "outside a scope");
        scope_with(limits(u64::MAX, Duration::from_secs(3600)), || {
            step(3);
            aside(|| {
                step(EVERY * 2 + 7);
                aside(|| step(4));
            });
            step(2);
            assert_eq!(spent(), u64::from(EVERY * 2 + 16));
            assert_eq!(spent_aside(), u64::from(EVERY * 2 + 11));
        });
    }

    #[test]
    fn optional_work_stops_at_its_allowance() {
        assert!(optional(u64::MAX), "outside a scope");
        scope_with(limits(u64::MAX, Duration::from_secs(3600)), || {
            assert!(optional(6));
            assert!(!optional(6));
            assert!(optional(4));
            assert!(!optional(1));
        });
    }

    #[test]
    fn outside_a_scope_nothing_unwinds() {
        for _ in 0..10 * EVERY {
            check();
        }
        step(u32::MAX);
    }

    #[test]
    fn work_past_its_budget_unwinds_at_the_same_point_every_time() {
        let run = || {
            let done = Cell::new(0u64);
            let payload = catch_unwind(AssertUnwindSafe(|| {
                scope_with(limits(100_000, Duration::from_secs(3600)), || {
                    loop {
                        check();
                        done.set(done.get() + 1);
                    }
                })
            }))
            .expect_err("the loop ends");
            assert!(
                exceeded(&*payload).is_some_and(|b| b.contains("100000 steps")),
                "{:?}",
                exceeded(&*payload)
            );
            done.get()
        };
        let first = run();
        assert!((100_000..=100_000 + u64::from(EVERY)).contains(&first), "{first}");
        assert_eq!(run(), first);
        // The scope is gone with the unwinding.
        step(u32::MAX);
    }

    #[test]
    fn the_time_limit_is_the_last_resort_and_says_so() {
        let started = Instant::now();
        let payload = catch_unwind(AssertUnwindSafe(|| {
            scope_with(limits(u64::MAX, Duration::from_millis(50)), || {
                loop {
                    check();
                }
            })
        }))
        .expect_err("the loop ends");
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(exceeded(&*payload).is_some_and(|b| b.contains("time limit")));
    }

    #[test]
    fn an_inner_scope_counts_on_in_the_outer_one() {
        let payload = catch_unwind(AssertUnwindSafe(|| {
            scope_with(limits(10_000, Duration::from_secs(3600)), || {
                scope(|| {
                    loop {
                        check();
                    }
                })
            })
        }))
        .expect_err("the loop ends");
        assert!(is_exceeded(&*payload));
    }

    #[test]
    fn work_within_its_budget_is_not_disturbed() {
        let sum = scope(|| (0..100_000u64).inspect(|_| check()).sum::<u64>());
        assert_eq!(sum, 4_999_950_000);
    }
}

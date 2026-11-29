//! The budget of time one file may take, enforced from inside long computations.
//!
//! Every analysis that can grow faster than its input has an explicit bound of its own: the
//! paths it keeps apart, the rounds of a fixpoint, the depth of a recursion. This crate is
//! the backstop behind them. The checker runs the analysis of each file in a [`scope`] with
//! a deadline; long loops call [`check`] now and then, which costs a thread-local counter on
//! most calls and a look at the clock on every [`EVERY`]th. Past the deadline, [`check`]
//! unwinds with an [`Exceeded`] payload, which the checker catches and turns into a note
//! that the file was skipped, instead of a hang. Code that catches panics of its own, such
//! as the guard around each rule, lets an [`Exceeded`] pass on ([`is_exceeded`]).
//!
//! Outside a scope, [`check`] never unwinds, so libraries and tests that do not set a budget
//! behave as before.

use std::any::Any;
use std::cell::Cell;
use std::time::{Duration, Instant};

/// How long the analysis of one file may take by default: hundreds of times what the
/// largest real files take, so that only input that would otherwise hang reaches it.
/// `TX0_FILE_TIME_LIMIT` (seconds) overrides it.
pub const FILE_TIME: Duration = Duration::from_secs(120);

/// Calls of [`check`] between two looks at the clock.
pub const EVERY: u32 = 1 << 10;

/// The payload a computation unwinds with when it has used up its budget, naming the
/// budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exceeded(pub String);

thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static COUNTDOWN: Cell<u32> = const { Cell::new(EVERY) };
}

/// The time budget of one file: [`FILE_TIME`], or what `TX0_FILE_TIME_LIMIT` says.
#[must_use]
pub fn file_time() -> Duration {
    static LIMIT: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();
    *LIMIT.get_or_init(|| {
        std::env::var("TX0_FILE_TIME_LIMIT")
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s > 0.0)
            .map_or(FILE_TIME, Duration::from_secs_f64)
    })
}

/// Runs `f` with a deadline `limit` from now on this thread, and restores the deadline
/// that was there before, also when `f` unwinds. A scope inside another never extends the
/// outer deadline.
pub fn scope<R>(limit: Duration, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Instant>);
    impl Drop for Restore {
        fn drop(&mut self) {
            DEADLINE.with(|d| d.set(self.0));
        }
    }
    let outer = DEADLINE.with(Cell::get);
    let mine = Instant::now().checked_add(limit);
    let deadline = match (outer, mine) {
        (Some(outer), Some(mine)) => Some(outer.min(mine)),
        (outer, mine) => outer.or(mine),
    };
    let _restore = Restore(outer);
    DEADLINE.with(|d| d.set(deadline));
    COUNTDOWN.with(|c| c.set(EVERY));
    f()
}

/// Unwinds with [`Exceeded`] if the deadline of the current [`scope`] has passed. Cheap
/// enough for the body of a loop: it looks at the clock on every [`EVERY`]th call.
#[inline]
pub fn check() {
    let due = COUNTDOWN.with(|c| {
        let n = c.get();
        if n > 1 {
            c.set(n - 1);
            false
        } else {
            c.set(EVERY);
            true
        }
    });
    if due {
        check_now();
    }
}

/// [`check`], looking at the clock now.
#[cold]
pub fn check_now() {
    let Some(deadline) = DEADLINE.with(Cell::get) else { return };
    if Instant::now() >= deadline {
        exceed(format!("the analysis took longer than its budget of {} s", file_time().as_secs()));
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

    #[test]
    fn outside_a_scope_nothing_unwinds() {
        for _ in 0..10 * EVERY {
            check();
        }
        check_now();
    }

    #[test]
    fn a_loop_past_its_deadline_unwinds_with_the_budget() {
        let started = Instant::now();
        let payload = catch_unwind(AssertUnwindSafe(|| {
            scope(Duration::from_millis(50), || {
                loop {
                    check();
                }
            })
        }))
        .expect_err("the loop ends");
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(exceeded(&*payload).is_some_and(|b| b.contains("budget")));
        // The deadline is gone with the scope.
        check_now();
    }

    #[test]
    fn an_inner_scope_does_not_extend_the_outer_one() {
        let payload = catch_unwind(AssertUnwindSafe(|| {
            scope(Duration::from_millis(20), || {
                scope(Duration::from_secs(3600), || {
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
        let sum = scope(Duration::from_secs(3600), || (0..100_000u64).inspect(|_| check()).sum::<u64>());
        assert_eq!(sum, 4_999_950_000);
    }
}

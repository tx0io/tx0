//! The model checker finds the bugs it is meant to find, and replays them.

use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use crate::sync::{self, AtomicU64, Condvar, Mutex, model};

fn failure(check: impl FnOnce() + panic::UnwindSafe) -> String {
    let payload = panic::catch_unwind(check).expect_err("the check fails");
    crate::wait::panic_message(payload.as_ref()).to_owned()
}

fn schedule(failure: &str) -> &str {
    failure.rsplit("schedule: ").next().expect("the failure names a schedule")
}

/// Two threads increment a counter with a separate load and store. One preemption between
/// them loses an update.
fn lost_update() {
    let counter = Arc::new(AtomicU64::new(0));
    let threads: Vec<_> = (0..2)
        .map(|i| {
            let counter = Arc::clone(&counter);
            sync::spawn(format!("t{i}"), move || {
                let value = counter.load();
                counter.store(value + 1);
            })
        })
        .collect();
    for thread in threads {
        thread.join();
    }
    assert_eq!(counter.load(), 2, "an update was lost");
}

#[test]
fn finds_a_lost_update_and_replays_it() {
    let found = failure(|| {
        model::check(1, lost_update);
    });
    assert!(found.contains("an update was lost"), "{found}");
    let replayed = failure(AssertUnwindSafe(|| model::replay(schedule(&found), lost_update)));
    assert!(replayed.contains("an update was lost"), "{replayed}");
}

#[test]
fn needs_a_preemption_to_lose_the_update() {
    // Without preemptions, each thread runs until it blocks or ends.
    assert_eq!(model::check(0, lost_update), 3);
}

#[test]
fn finds_a_deadlock() {
    let found = failure(|| {
        model::check(2, || {
            let locks = Arc::new((Mutex::new(()), Mutex::new(())));
            let other = Arc::clone(&locks);
            let thread = sync::spawn("t".into(), move || {
                let _b = other.1.lock();
                let _a = other.0.lock();
            });
            {
                let _a = locks.0.lock();
                let _b = locks.1.lock();
            }
            thread.join();
        });
    });
    assert!(found.starts_with("deadlock"), "{found}");
}

#[test]
fn finds_a_lost_wakeup() {
    // The flag is checked outside the lock, so the notification can come between the check
    // and the wait.
    let found = failure(|| {
        model::check(2, || {
            let state = Arc::new((Mutex::new(false), Condvar::new(), AtomicU64::new(0)));
            let other = Arc::clone(&state);
            let thread = sync::spawn("t".into(), move || {
                other.2.store(1);
                *other.0.lock() = true;
                other.1.notify_all();
            });
            if state.2.load() == 0 {
                let guard = state.0.lock();
                drop(state.1.wait(guard));
            }
            thread.join();
        });
    });
    assert!(found.starts_with("deadlock"), "{found}");
}

#[test]
fn explores_every_interleaving_without_a_bound() {
    // Two threads with two scheduling points each, plus the spawn and join of the main thread.
    let executions = model::check(10, || {
        let counter = Arc::new(AtomicU64::new(0));
        let other = Arc::clone(&counter);
        let thread = sync::spawn("t".into(), move || {
            other.load();
            other.load();
        });
        counter.load();
        counter.load();
        thread.join();
    });
    assert!(executions >= 6, "at least the six interleavings of two pairs: {executions}");
}

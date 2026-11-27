//! Small scenarios of the engine, with all interleavings up to a bound explored by the model
//! checker. Every execution builds its own engine, so the workers are model threads too.

use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex as StdMutex};

use super::cancellation::Tree;
use super::{FanRing, Number, Ring, StrictSum, Succ, Sum, preemptions, run, set, workspace};
use crate::sync::{self, model};
use crate::{Durability, Priority};

/// Runs `request` on a model thread and returns a handle to its result.
fn spawn<T: Send + 'static>(
    request: impl FnOnce() -> T + Send + 'static,
) -> (sync::JoinHandle, Arc<StdMutex<Option<T>>>) {
    let result = Arc::new(StdMutex::new(None));
    let slot = Arc::clone(&result);
    let handle = sync::spawn("request".into(), move || {
        let value = request();
        *slot.lock().unwrap() = Some(value);
    });
    (handle, result)
}

fn take<T>(result: &StdMutex<Option<T>>) -> T {
    result.lock().unwrap().take().expect("the request finished")
}

#[test]
fn requests_for_one_slot_compute_it_once() {
    model::check(preemptions(2), || {
        let ws = workspace(1);
        set(&ws, 1, 5);
        let other = Arc::clone(&ws);
        let (handle, result) = spawn(move || *run::<Succ>(&other, &1).unwrap());
        assert_eq!(*run::<Succ>(&ws, &1).unwrap(), 6);
        handle.join();
        assert_eq!(take(&result), 6);
        assert_eq!(ws.stats().computed("succ"), 1);
        assert_eq!(ws.running(), 0);
    });
}

#[test]
fn fan_out_items_share_slots_across_workers() {
    model::check(preemptions(1), || {
        let ws = workspace(2);
        set(&ws, 1, 5);
        assert_eq!(*run::<Sum>(&ws, &vec![1, 2, 1]).unwrap(), 6 + 1 + 6);
        let stats = ws.stats();
        assert_eq!((stats.computed("succ"), stats.computed("sum")), (2, 1));
    });
}

/// A failed item ends the fan-out with its panic, whichever items before it were claimed but
/// had not started when it failed.
#[test]
fn a_failed_fan_out_item_is_reported_under_any_schedule() {
    let failure = |threads| {
        let ws = workspace(threads);
        set(&ws, 1, 1);
        set(&ws, 2, 2);
        let payload = panic::catch_unwind(AssertUnwindSafe(|| run::<StrictSum>(&ws, &vec![1, 2, 3])))
            .expect_err("a panic");
        crate::wait::panic_message(payload.as_ref()).to_owned()
    };
    let expected = failure(1);
    assert!(expected.contains("no number at 3"), "{expected}");
    model::sample(tx0_testkit::cases(200), move || assert_eq!(failure(3), expected));
}

#[test]
fn verification_of_a_group_runs_in_parallel() {
    model::check(preemptions(1), || {
        let ws = workspace(2);
        assert_eq!(*run::<Sum>(&ws, &vec![1, 2]).unwrap(), 2);
        set(&ws, 2, 3);
        assert_eq!(*run::<Sum>(&ws, &vec![1, 2]).unwrap(), 5);
        let stats = ws.stats();
        assert_eq!((stats.computed("succ"), stats.reused("succ"), stats.computed("sum")), (3, 1, 2));
    });
}

/// A cycle through a `get_all`, so that its nodes may be held by different threads. Every
/// schedule must end with the same report instead of hanging.
#[test]
fn cycles_across_threads_are_reported_identically() {
    let cycle = |threads| {
        let ws = workspace(threads);
        set(&ws, 0, 2);
        let payload = panic::catch_unwind(AssertUnwindSafe(|| run::<Ring>(&ws, &0))).expect_err("a cycle");
        assert_eq!(ws.running(), 0);
        crate::wait::panic_message(payload.as_ref()).to_owned()
    };
    let expected = cycle(1);
    assert_eq!(expected, "query cycle: ring(1) -> ring(0) -> ring(1)");
    model::check(preemptions(1), move || assert_eq!(cycle(2), expected));
}

/// A cycle through nested fan-outs: a thread that finds it while waiting for its fan-out may
/// hold no slot that anyone on the cycle waits for.
#[test]
fn cycles_through_nested_fan_outs_are_reported() {
    let cycle = |threads| {
        let ws = workspace(threads);
        set(&ws, 0, 3);
        let payload = panic::catch_unwind(AssertUnwindSafe(|| run::<FanRing>(&ws, &0))).expect_err("a cycle");
        assert_eq!(ws.running(), 0);
        crate::wait::panic_message(payload.as_ref()).to_owned()
    };
    let expected = cycle(1);
    assert_eq!(expected, "query cycle: fan_ring(1) -> fan_ring(2) -> fan_ring(0) -> fan_ring(1)");
    model::sample(tx0_testkit::cases(200), move || assert_eq!(cycle(3), expected));
}

#[test]
fn edits_cancel_running_requests() {
    model::check(preemptions(1), || {
        let ws = workspace(1);
        set(&ws, 1, 5);
        let snapshot = ws.snapshot(Priority::Interactive);
        let (handle, result) = spawn(move || snapshot.run::<Sum>(&vec![1, 2]).map(|v| *v));
        set(&ws, 1, 7);
        handle.join();
        if let Ok(value) = take(&result) {
            assert_eq!(value, 6 + 1, "a request that was not cancelled saw the old revision");
        }
        assert_eq!(ws.running(), 0);
        assert_eq!(*run::<Sum>(&ws, &vec![1, 2]).unwrap(), 8 + 1);
    });
}

#[test]
fn background_requests_reach_a_worker_that_takes_them() {
    model::check(preemptions(2), || {
        let ws = workspace(2);
        let mut edit = ws.edit();
        edit.set::<Number>(1, 1, Durability::High);
        edit.commit();
        assert_eq!(*ws.snapshot(Priority::Background).run::<Succ>(&1).unwrap(), 2);
    });
}

/// Larger than what exhaustive search covers: three workers, two concurrent requests on
/// overlapping parts of a tree, and an edit that cancels whichever is still running.
#[test]
fn random_schedules_of_requests_and_edits_stay_consistent() {
    model::sample(tx0_testkit::cases(100), || {
        let ws = workspace(3);
        set(&ws, 3, 1);
        let old = ws.freeze();
        let readers: Vec<_> = [0, 1]
            .into_iter()
            .map(|root| {
                let snapshot = ws.snapshot(Priority::Interactive);
                (root, spawn(move || snapshot.run::<Tree>(&root).map(|v| *v)))
            })
            .collect();
        set(&ws, 4, 2);
        for (root, (handle, result)) in readers {
            handle.join();
            if let Ok(value) = take(&result) {
                assert_eq!(
                    value,
                    *run::<Tree>(&old, &root).unwrap(),
                    "a finished request saw the old revision"
                );
            }
        }
        assert_eq!(ws.running(), 0);
        let new = ws.freeze();
        for root in [0, 1] {
            assert_eq!(*run::<Tree>(&ws, &root).unwrap(), *run::<Tree>(&new, &root).unwrap());
        }
    });
}

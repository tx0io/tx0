//! Cancellation at every cancellation point leaves the workspace consistent: no slot stays
//! `Running`, and the next request returns what a computation from scratch returns.

use std::sync::{Arc, Mutex as StdMutex, PoisonError};

use tx0_testkit::{Rng, for_each_seed};

use super::{Number, set, workspace};
use crate::sync::AtomicBool;
use crate::{Cx, Priority, Query, Workspace};

/// The request to cancel, and how many of its cancellation points are left before that.
static TRIP: StdMutex<Option<(Arc<AtomicBool>, u64)>> = StdMutex::new(None);

/// Called at every cancellation point. Cancels the armed request at its chosen point.
pub(crate) fn point(cancelled: &Arc<AtomicBool>) {
    let mut trip = TRIP.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((target, left)) = &mut *trip
        && Arc::ptr_eq(target, cancelled)
    {
        *left -= 1;
        if *left == 0 {
            cancelled.store(true);
            *trip = None;
        }
    }
}

/// A binary tree of queries over the inputs. Inner nodes read their children with `get_all`
/// at even keys and one by one at odd keys, and charge a step per child.
pub(crate) struct Tree;
impl Query for Tree {
    const NAME: &'static str = "tree";
    type Key = u32;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &u32) -> u64 {
        let own = cx.input::<Number>(key).map_or(0, |n| *n);
        if *key >= 15 {
            return own;
        }
        let children = [2 * key + 1, 2 * key + 2];
        let values: Vec<u64> = if key.is_multiple_of(2) {
            cx.get_all::<Tree>(&children).iter().map(|v| **v).collect()
        } else {
            children.iter().map(|child| *cx.get::<Tree>(child)).collect()
        };
        for _ in &values {
            let _ = cx.steps().charge(1);
        }
        (own + values.iter().sum::<u64>()) % 7
    }
}

fn tree(ws: &Workspace) -> u64 {
    *ws.snapshot(Priority::Interactive).run::<Tree>(&0).expect("not cancelled")
}

/// A workspace with the changes applied one edit at a time, reading the tree after each.
fn replay(threads: usize, changes: &[(u32, u64)]) -> Arc<Workspace> {
    let ws = workspace(threads);
    for &(key, value) in changes {
        set(&ws, key, value);
        tree(&ws);
    }
    ws
}

/// Runs the tree after the last change, cancelled at its `k`-th cancellation point. Returns
/// whether the request was cancelled.
fn cancel_at(threads: usize, changes: &[(u32, u64)], k: u64) -> bool {
    let (last, before) = changes.split_last().expect("a change");
    let ws = replay(threads, before);
    set(&ws, last.0, last.1);

    let snapshot = ws.snapshot(Priority::Interactive);
    *TRIP.lock().unwrap() = Some((Arc::clone(&snapshot.cancelled), k));
    let result = snapshot.run::<Tree>(&0);
    let reached = TRIP.lock().unwrap().take().is_none();
    let context = format!("{threads} threads, cancelled at point {k}");
    assert_eq!(ws.running(), 0, "{context}");
    assert_eq!(
        result.is_err(),
        reached,
        "{context}: a request is cancelled exactly when its point is reached"
    );

    let expected = tree(&ws.freeze());
    drop(ws.edit());
    assert_eq!(tree(&ws), expected, "{context}");
    if let Ok(value) = result {
        assert_eq!(*value, expected, "{context}");
    }
    reached
}

#[test]
fn cancellation_at_every_point_leaves_the_workspace_consistent() {
    for_each_seed(24, |seed| {
        let mut rng = Rng::new(seed);
        let threads = *rng.pick(&[1, 2, 7]);
        // Every node reads its own number, and every change sets a new one.
        let changes: Vec<(u32, u64)> =
            (1..=rng.below(6) + 1).map(|i| (u32::try_from(rng.below(31)).expect("small"), i)).collect();
        let mut points = 0;
        while cancel_at(threads, &changes, points + 1) {
            points += 1;
        }
        assert!(points > 0, "every request has cancellation points");
    });
}

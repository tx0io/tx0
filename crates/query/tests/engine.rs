//! Behaviour of single queries, with every thread count.

mod common;

use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use common::{Db, THREADS, message};
use tx0_query::{Cx, Durability, Exhausted, Input, Priority, Query, Registry};

struct Number;
impl Input for Number {
    const NAME: &'static str = "number";
    type Key = &'static str;
    type Value = u64;
}

struct Parity;
impl Query for Parity {
    const NAME: &'static str = "parity";
    type Key = &'static str;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &Self::Key) -> u64 {
        cx.input::<Number>(key).map_or(0, |n| *n % 2)
    }
}

struct Label;
impl Query for Label {
    const NAME: &'static str = "label";
    type Key = &'static str;
    type Value = String;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &Self::Key) -> String {
        if *cx.get::<Parity>(key) == 0 { "even".into() } else { "odd".into() }
    }
}

const LOW: Durability = Durability::Low;

fn registry() -> Registry {
    Registry::new()
        .input::<Number>()
        .input::<Switch>()
        .input::<Settings>()
        .query::<Parity>()
        .query::<Label>()
        .query::<SelfLoop>()
        .query::<Branch>()
        .query::<Check>()
        .query::<Count>()
        .query::<Warnings>()
        .query::<Scaled>()
        .query::<Total>()
        .query::<Budgeted>()
        .query::<Wrong>()
}

fn each_thread_count(test: impl Fn(&Db)) {
    for threads in THREADS {
        test(&Db::new(threads, registry()));
    }
}

#[test]
fn handles_can_be_shared_between_threads() {
    fn shared<T: Send + Sync>() {}
    fn sent<T: Send>() {}
    shared::<tx0_query::Engine>();
    shared::<tx0_query::Workspace>();
    shared::<tx0_query::Snapshot>();
    sent::<tx0_query::Edit<'_>>();
}

#[test]
fn computes_once_and_reuses() {
    each_thread_count(|db| {
        db.set::<Number>("a", 1, LOW);
        assert_eq!(*db.get::<Label>(&"a"), "odd");
        assert_eq!(*db.get::<Label>(&"a"), "odd");
        let stats = db.stats();
        assert_eq!(stats.computed("label"), 1);
        assert_eq!(stats.computed("parity"), 1);
    });
}

#[test]
fn early_cutoff_stops_at_unchanged_value() {
    each_thread_count(|db| {
        db.set::<Number>("a", 1, LOW);
        db.get::<Label>(&"a");
        db.reset_stats();

        db.set::<Number>("a", 3, LOW);
        assert_eq!(*db.get::<Label>(&"a"), "odd");
        let stats = db.stats();
        assert_eq!(stats.computed("parity"), 1, "parity reads the changed input");
        assert_eq!(stats.computed("label"), 0, "label is cut off");
        assert_eq!(stats.reused("label"), 1);

        db.set::<Number>("a", 4, LOW);
        assert_eq!(*db.get::<Label>(&"a"), "even");
        assert_eq!(db.stats().computed("label"), 1);
    });
}

#[test]
fn unrelated_change_recomputes_nothing() {
    each_thread_count(|db| {
        db.set::<Number>("a", 1, LOW);
        db.set::<Number>("b", 2, LOW);
        db.get::<Label>(&"a");
        db.reset_stats();

        db.set::<Number>("b", 5, LOW);
        db.get::<Label>(&"a");
        assert!(db.stats().computed.is_empty());
    });
}

#[test]
fn setting_an_equal_value_is_not_a_change() {
    each_thread_count(|db| {
        let before = db.set::<Number>("a", 1, LOW);
        assert_eq!(db.set::<Number>("a", 1, LOW), before);
        assert!(db.set::<Number>("a", 1, Durability::High) > before, "a new durability is a change");
    });
}

#[test]
fn one_edit_is_one_revision() {
    each_thread_count(|db| {
        let before = db.revision();
        let mut edit = db.ws.edit();
        edit.set::<Number>("a", 1, LOW);
        edit.set::<Number>("b", 2, LOW);
        assert_eq!(edit.commit().get(), before.get() + 1);
        drop(db.ws.edit());
        assert_eq!(db.revision().get(), before.get() + 1, "an edit without changes keeps the revision");
    });
}

#[test]
fn missing_and_removed_inputs_are_tracked() {
    each_thread_count(|db| {
        assert_eq!(*db.get::<Parity>(&"x"), 0);
        db.set::<Number>("x", 7, LOW);
        assert_eq!(*db.get::<Parity>(&"x"), 1);
        db.remove::<Number>(&"x");
        assert_eq!(*db.get::<Parity>(&"x"), 0);
    });
}

struct SelfLoop;
impl Query for SelfLoop {
    const NAME: &'static str = "self_loop";
    type Key = u32;
    type Value = u32;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &u32) -> u32 {
        *cx.get::<SelfLoop>(&((key + 1) % 3))
    }
}

/// The path starts at the node with the smallest stable key, wherever the cycle is entered.
#[test]
fn cycles_are_reported_with_their_path() {
    each_thread_count(|db| {
        for start in 0..3 {
            let panic = panic::catch_unwind(AssertUnwindSafe(|| db.get::<SelfLoop>(&start))).unwrap_err();
            assert_eq!(
                message(panic.as_ref()),
                "query cycle: self_loop(1) -> self_loop(2) -> self_loop(0) -> self_loop(1)"
            );
        }
        db.set::<Number>("a", 1, LOW);
        assert_eq!(*db.get::<Label>(&"a"), "odd", "the workspace stays usable");
    });
}

/// A query whose reads depend on an input: after the switch, the stale branch must not be
/// evaluated at all.
struct Switch;
impl Input for Switch {
    const NAME: &'static str = "switch";
    type Key = ();
    type Value = bool;
}

struct Branch;
impl Query for Branch {
    const NAME: &'static str = "branch";
    type Key = ();
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, (): &()) -> u64 {
        if cx.input::<Switch>(&()).is_some_and(|on| *on) {
            *cx.get::<Parity>(&"left")
        } else {
            *cx.get::<Parity>(&"right") + 10
        }
    }
}

#[test]
fn dependencies_follow_the_last_execution() {
    each_thread_count(|db| {
        db.set::<Switch>((), true, LOW);
        db.set::<Number>("left", 1, LOW);
        assert_eq!(*db.get::<Branch>(&()), 1);

        db.set::<Switch>((), false, LOW);
        db.set::<Number>("right", 2, LOW);
        assert_eq!(*db.get::<Branch>(&()), 10);
        db.reset_stats();

        db.set::<Number>("left", 2, LOW);
        assert_eq!(*db.get::<Branch>(&()), 10);
        assert!(db.stats().computed.is_empty(), "left is no longer read");
    });
}

/// Emits one warning per odd number and returns how many numbers it saw.
struct Check;
impl Query for Check {
    const NAME: &'static str = "check";
    type Key = Vec<&'static str>;
    type Value = usize;
    type Emit = String;
    fn compute(cx: &Cx<'_>, keys: &Vec<&'static str>) -> usize {
        for (key, parity) in keys.iter().zip(cx.get_all::<Parity>(keys)) {
            if *parity == 1 {
                cx.emit(format!("{key} is odd"));
            }
        }
        keys.len()
    }
}

struct Count;
impl Query for Count {
    const NAME: &'static str = "count";
    type Key = Vec<&'static str>;
    type Value = usize;
    type Emit = ();
    fn compute(cx: &Cx<'_>, keys: &Vec<&'static str>) -> usize {
        *cx.get::<Check>(keys)
    }
}

struct Warnings;
impl Query for Warnings {
    const NAME: &'static str = "warnings";
    type Key = Vec<&'static str>;
    type Value = Vec<String>;
    type Emit = ();
    fn compute(cx: &Cx<'_>, keys: &Vec<&'static str>) -> Vec<String> {
        cx.emitted::<Check>(keys).to_vec()
    }
}

#[test]
fn emitted_items_and_values_are_cut_off_separately() {
    each_thread_count(|db| {
        let keys = vec!["a", "b", "c", "d"];
        db.set::<Number>("a", 1, LOW);
        db.set::<Number>("b", 2, LOW);
        assert_eq!(*db.get::<Count>(&keys), 4);
        assert_eq!(*db.get::<Warnings>(&keys), ["a is odd"]);
        assert_eq!(&*db.emitted::<Check>(&keys), ["a is odd"]);
        db.reset_stats();

        db.set::<Number>("b", 3, LOW);
        assert_eq!(*db.get::<Count>(&keys), 4);
        assert_eq!(*db.get::<Warnings>(&keys), ["a is odd", "b is odd"]);
        let stats = db.stats();
        assert_eq!(stats.computed("check"), 1);
        assert_eq!(stats.computed("count"), 0, "the value of check did not change");
        assert_eq!(stats.computed("warnings"), 1);
        assert_eq!(stats.reused("parity"), 3, "every key of the group is verified");
    });
}

struct Wrong;
impl Query for Wrong {
    const NAME: &'static str = "wrong";
    type Key = ();
    type Value = ();
    type Emit = String;
    fn compute(cx: &Cx<'_>, (): &()) {
        cx.emit(1u32);
    }
}

#[test]
fn panics_reach_the_request_and_leave_the_workspace_usable() {
    each_thread_count(|db| {
        let panic = panic::catch_unwind(AssertUnwindSafe(|| db.get::<Wrong>(&()))).unwrap_err();
        assert_eq!(message(panic.as_ref()), "emitted item is not of the query's Emit type");
        db.set::<Number>("a", 1, LOW);
        assert_eq!(*db.get::<Label>(&"a"), "odd");
    });
}

struct Settings;
impl Input for Settings {
    const NAME: &'static str = "settings";
    type Key = ();
    type Value = u64;
}

struct Scaled;
impl Query for Scaled {
    const NAME: &'static str = "scaled";
    type Key = ();
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, (): &()) -> u64 {
        cx.input::<Settings>(&()).map_or(1, |s| *s) * 10
    }
}

struct Total;
impl Query for Total {
    const NAME: &'static str = "total";
    type Key = ();
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, (): &()) -> u64 {
        *cx.get::<Scaled>(&()) + 1
    }
}

#[test]
fn durable_results_skip_verification() {
    each_thread_count(|db| {
        db.set::<Settings>((), 3, Durability::High);
        db.set::<Number>("a", 1, LOW);
        assert_eq!(*db.get::<Total>(&()), 31);
        db.reset_stats();

        db.set::<Number>("a", 2, LOW);
        assert_eq!(*db.get::<Total>(&()), 31);
        let stats = db.stats();
        assert_eq!(stats.reused("total"), 1);
        assert_eq!(stats.reused("scaled"), 0, "total is reused without looking at its dependencies");

        db.set::<Settings>((), 4, Durability::High);
        assert_eq!(*db.get::<Total>(&()), 41);
    });
}

#[test]
fn lowering_durability_is_seen_by_later_changes() {
    each_thread_count(|db| {
        db.set::<Settings>((), 3, Durability::High);
        assert_eq!(*db.get::<Total>(&()), 31);
        db.set::<Settings>((), 3, LOW);
        assert_eq!(*db.get::<Total>(&()), 31);
        db.set::<Settings>((), 5, LOW);
        assert_eq!(*db.get::<Total>(&()), 51);
    });
}

struct Budgeted;
impl Query for Budgeted {
    const NAME: &'static str = "budgeted";
    const STEP_LIMIT: u64 = 10;
    type Key = u64;
    type Value = Result<u64, ()>;
    type Emit = ();
    fn compute(cx: &Cx<'_>, n: &u64) -> Result<u64, ()> {
        for _ in 0..*n {
            cx.steps().charge(3).map_err(|Exhausted| ())?;
        }
        Ok(cx.steps().used())
    }
}

#[test]
fn step_budgets_are_per_execution() {
    each_thread_count(|db| {
        assert_eq!(*db.get::<Budgeted>(&3), Ok(9));
        assert_eq!(*db.get::<Budgeted>(&4), Err(()));
        assert_eq!(*db.get::<Budgeted>(&2), Ok(6), "nothing carries over from other executions");
    });
}

#[test]
fn values_are_shared_not_copied() {
    each_thread_count(|db| {
        db.set::<Number>("a", 1, LOW);
        let first = db.get::<Label>(&"a");
        db.set::<Number>("a", 3, LOW);
        assert!(Arc::ptr_eq(&first, &db.get::<Label>(&"a")), "an equal value keeps its allocation");
    });
}

#[test]
fn snapshots_of_a_replaced_revision_are_cancelled() {
    each_thread_count(|db| {
        db.set::<Number>("a", 1, LOW);
        let old = db.ws.snapshot(Priority::Interactive);
        assert_eq!(old.run::<Label>(&"a").as_deref().map(String::as_str), Ok("odd"));
        db.set::<Number>("a", 2, LOW);
        assert!(old.run::<Label>(&"a").is_err());
        assert_eq!(*db.get::<Label>(&"a"), "even");
    });
}

#[test]
fn frozen_workspaces_keep_their_inputs() {
    each_thread_count(|db| {
        db.set::<Number>("a", 1, LOW);
        let frozen = db.ws.freeze();
        db.set::<Number>("a", 2, LOW);
        let snapshot = frozen.snapshot(Priority::Background);
        assert_eq!(*snapshot.run::<Label>(&"a").unwrap(), "odd");
        assert_eq!(*db.get::<Label>(&"a"), "even");
        db.set::<Number>("a", 4, LOW);
        assert_eq!(*snapshot.run::<Label>(&"a").unwrap(), "odd", "edits elsewhere never cancel it");
    });
}

#[test]
#[should_panic(expected = "a frozen workspace cannot be edited")]
fn frozen_workspaces_cannot_be_edited() {
    let db = Db::new(1, registry());
    drop(db.ws.freeze().edit());
}

#[test]
#[should_panic(expected = "`unregistered` is not registered")]
fn unregistered_queries_are_reported() {
    struct Unregistered;
    impl Query for Unregistered {
        const NAME: &'static str = "unregistered";
        type Key = ();
        type Value = ();
        type Emit = ();
        fn compute(_: &Cx<'_>, (): &()) {}
    }
    Db::new(1, registry()).get::<Unregistered>(&());
}

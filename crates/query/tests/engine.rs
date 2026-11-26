use tx0_query::{Db, Input, Query};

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
    fn compute(db: &Db, key: &Self::Key) -> u64 {
        db.input::<Number>(key).unwrap_or(0) % 2
    }
}

struct Label;
impl Query for Label {
    const NAME: &'static str = "label";
    type Key = &'static str;
    type Value = String;
    fn compute(db: &Db, key: &Self::Key) -> String {
        if db.get::<Parity>(key) == 0 { "even".into() } else { "odd".into() }
    }
}

#[test]
fn computes_once_and_reuses() {
    let mut db = Db::new();
    db.set::<Number>("a", 1);
    assert_eq!(db.get::<Label>(&"a"), "odd");
    assert_eq!(db.get::<Label>(&"a"), "odd");
    let stats = db.stats();
    assert_eq!(stats.computed("label"), 1);
    assert_eq!(stats.computed("parity"), 1);
}

#[test]
fn early_cutoff_stops_at_unchanged_value() {
    let mut db = Db::new();
    db.set::<Number>("a", 1);
    db.get::<Label>(&"a");
    db.reset_stats();

    db.set::<Number>("a", 3);
    assert_eq!(db.get::<Label>(&"a"), "odd");
    let stats = db.stats();
    assert_eq!(stats.computed("parity"), 1, "parity reads the changed input");
    assert_eq!(stats.computed("label"), 0, "label is cut off");
    assert_eq!(stats.reused("label"), 1);

    db.set::<Number>("a", 4);
    assert_eq!(db.get::<Label>(&"a"), "even");
    assert_eq!(db.stats().computed("label"), 1);
}

#[test]
fn unrelated_change_recomputes_nothing() {
    let mut db = Db::new();
    db.set::<Number>("a", 1);
    db.set::<Number>("b", 2);
    db.get::<Label>(&"a");
    db.reset_stats();

    db.set::<Number>("b", 5);
    db.get::<Label>(&"a");
    assert!(db.stats().computed.is_empty());
}

#[test]
fn setting_an_equal_value_is_not_a_change() {
    let mut db = Db::new();
    db.set::<Number>("a", 1);
    let before = db.revision();
    db.set::<Number>("a", 1);
    assert_eq!(db.revision(), before);
}

#[test]
fn missing_and_removed_inputs_are_tracked() {
    let mut db = Db::new();
    assert_eq!(db.get::<Parity>(&"x"), 0);
    db.set::<Number>("x", 7);
    assert_eq!(db.get::<Parity>(&"x"), 1);
    db.remove::<Number>("x");
    assert_eq!(db.get::<Parity>(&"x"), 0);
}

struct SelfLoop;
impl Query for SelfLoop {
    const NAME: &'static str = "self_loop";
    type Key = u32;
    type Value = u32;
    fn compute(db: &Db, key: &u32) -> u32 {
        db.get::<SelfLoop>(&((key + 1) % 3))
    }
}

#[test]
#[should_panic(expected = "query cycle: self_loop(0) -> self_loop(1) -> self_loop(2) -> self_loop(0)")]
fn cycles_are_reported_with_their_path() {
    let db = Db::new();
    db.get::<SelfLoop>(&0);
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
    fn compute(db: &Db, (): &()) -> u64 {
        if db.input::<Switch>(&()).unwrap_or(false) {
            db.get::<Parity>(&"left")
        } else {
            db.get::<Parity>(&"right") + 10
        }
    }
}

#[test]
fn dependencies_follow_the_last_execution() {
    let mut db = Db::new();
    db.set::<Switch>((), true);
    db.set::<Number>("left", 1);
    assert_eq!(db.get::<Branch>(&()), 1);

    db.set::<Switch>((), false);
    db.set::<Number>("right", 2);
    assert_eq!(db.get::<Branch>(&()), 10);
    db.reset_stats();

    db.set::<Number>("left", 2);
    assert_eq!(db.get::<Branch>(&()), 10);
    assert!(db.stats().computed.is_empty(), "left is no longer read");
}

use std::collections::HashMap;
use std::rc::Rc;

use tx0_summary::IssueKind;

use super::{Env, Eval, Fid, Found};
use crate::record::{Arg, CallRec, Cond, Event, EventKind, Fact, Latent, Need, Record};

/// Records in one file, resolved by their keys.
struct Mock {
    records: Vec<Rc<Record>>,
    by_key: HashMap<String, Vec<u32>>,
}

impl Mock {
    fn new(records: Vec<Record>) -> Self {
        let mut by_key: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, r) in records.iter().enumerate() {
            by_key.entry(r.key.clone()).or_default().push(u32::try_from(i).unwrap());
        }
        Self { records: records.into_iter().map(Rc::new).collect(), by_key }
    }

    fn findings(&mut self, kinds: &[EventKind]) -> Vec<Found> {
        let count = u32::try_from(self.records.len()).unwrap();
        Eval::new(self).findings(0, count, kinds)
    }
}

impl Env for Mock {
    fn record(&mut self, f: Fid) -> Option<Rc<Record>> {
        self.records.get(f.1 as usize).cloned()
    }

    fn resolve(&mut self, _: Fid, target: &str) -> Vec<Fid> {
        self.by_key.get(target).map(|v| v.iter().map(|&i| (0, i)).collect()).unwrap_or_default()
    }
}

fn call(target: u16, args: Vec<Arg>, must: bool) -> CallRec {
    CallRec { target, args, must }
}

fn func(key: &str, params: u16) -> Record {
    Record { key: key.into(), params, ..Record::default() }
}

#[test]
fn freed_by_a_wrapper_two_levels_down() {
    // drop(p) { free(p); }   destroy(p) { drop(p); }   use() { destroy(q); q->x; }
    let mut drop = func("drop", 1);
    drop.facts.push(Fact::Releases { param: 0, needs: vec![] });
    let mut destroy = func("destroy", 1);
    destroy.targets.push("drop".into());
    destroy.calls.push(call(0, vec![Arg::Unknown], true));
    destroy.facts.push(Fact::Releases { param: 0, needs: vec![Need::Released { site: 0, arg: 0 }] });
    let mut user = func("user", 0);
    user.targets.push("destroy".into());
    user.calls.push(call(0, vec![Arg::Unknown], true));
    user.call_anchors.push(1);
    user.events.push(Event {
        kind: EventKind::UseAfterFree,
        needs: vec![Need::Released { site: 0, arg: 0 }],
        name: "q".into(),
        anchor: 2,
    });
    let mut m = Mock::new(vec![drop, destroy, user]);
    let found = m.findings(&[EventKind::UseAfterFree]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].callee, "destroy");
    assert_eq!(found[0].anchor, 2);
    assert!(m.findings(&[EventKind::DoubleFree]).is_empty());
}

#[test]
fn unknown_and_ambiguous_callees_do_nothing() {
    let mut a = func("rel", 1);
    a.facts.push(Fact::Releases { param: 0, needs: vec![] });
    // A second `rel` that does not release: the call may mean either.
    let b = func("rel", 1);
    let mut user = func("user", 0);
    user.targets = vec!["rel".into(), "missing".into()];
    user.calls = vec![call(0, vec![Arg::Unknown], true), call(1, vec![Arg::Unknown], true)];
    user.call_anchors = vec![1, 2];
    for site in 0..2 {
        user.events.push(Event {
            kind: EventKind::UseAfterFree,
            needs: vec![Need::Released { site, arg: 0 }],
            name: "q".into(),
            anchor: 3 + u32::from(site),
        });
    }
    let mut m = Mock::new(vec![a, b, user]);
    assert!(m.findings(&[EventKind::UseAfterFree]).is_empty());
}

#[test]
fn recursion_releases_nothing() {
    let mut r = func("r", 1);
    r.targets.push("r".into());
    r.calls.push(call(0, vec![Arg::Param(0)], true));
    r.facts.push(Fact::Releases { param: 0, needs: vec![Need::Released { site: 0, arg: 0 }] });
    r.events.push(Event {
        kind: EventKind::DoubleFree,
        needs: vec![Need::Released { site: 0, arg: 0 }],
        name: "p".into(),
        anchor: 1,
    });
    let mut m = Mock::new(vec![r]);
    assert!(m.findings(&[EventKind::DoubleFree]).is_empty());
}

#[test]
fn zero_passed_to_a_divisor_and_lifted_through_a_wrapper() {
    // avg(t, n) { return t / n; }   mean(xs, n) { return avg(sum(xs), n); }
    // main() { avg(1, 0); mean(xs, 0); mean(xs, 2); }
    let mut avg = func("avg", 2);
    avg.latent.push(Latent { kind: IssueKind::DivZero, when: Cond::Zero(1) });
    let mut mean = func("mean", 2);
    mean.targets.push("avg".into());
    mean.calls.push(call(0, vec![Arg::Unknown, Arg::Param(1)], true));
    let mut main = func("main", 0);
    main.targets = vec!["avg".into(), "mean".into()];
    main.calls = vec![
        call(0, vec![Arg::Int(1), Arg::Int(0)], true),
        call(1, vec![Arg::Unknown, Arg::Int(0)], false),
        call(1, vec![Arg::Unknown, Arg::Int(2)], false),
    ];
    main.call_anchors = vec![10, 11, 12];
    let mut m = Mock::new(vec![avg, mean, main]);
    let found = m.findings(&[EventKind::DivZero]);
    let anchors: Vec<u32> = found.iter().map(|f| f.anchor).collect();
    assert_eq!(anchors, vec![10, 11]);
    assert_eq!(found[1].through, vec!["avg".to_owned()]);
}

#[test]
fn a_conditional_call_does_not_lift() {
    let mut avg = func("avg", 2);
    avg.latent.push(Latent { kind: IssueKind::DivZero, when: Cond::Zero(1) });
    let mut maybe = func("maybe", 2);
    maybe.targets.push("avg".into());
    maybe.calls.push(call(0, vec![Arg::Unknown, Arg::Param(1)], false));
    let mut main = func("main", 0);
    main.targets = vec!["maybe".into()];
    main.calls = vec![call(0, vec![Arg::Unknown, Arg::Int(0)], true)];
    main.call_anchors = vec![10];
    let mut m = Mock::new(vec![avg, maybe, main]);
    assert!(m.findings(&[EventKind::DivZero]).is_empty());
}

#[test]
fn length_as_index_is_past_the_end_on_terms() {
    let mut get = func("get", 2);
    get.latent.push(Latent { kind: IssueKind::OutOfBounds, when: Cond::PastEnd { index: 1, array: 0 } });
    get.latent.push(Latent { kind: IssueKind::OutOfBounds, when: Cond::Negative(1) });
    let mut main = func("main", 1);
    main.targets = vec!["get".into()];
    main.calls = vec![
        call(0, vec![Arg::Param(0), Arg::LenOf(0)], true),
        call(0, vec![Arg::Local(4), Arg::LenOfLocal(4)], true),
        call(0, vec![Arg::Local(4), Arg::LenOfLocal(5)], true),
        call(0, vec![Arg::Local(4), Arg::Int(-1)], true),
        call(0, vec![Arg::Local(4), Arg::Int(3)], true),
    ];
    main.call_anchors = vec![10, 11, 12, 13, 14];
    let mut m = Mock::new(vec![get, main]);
    let anchors: Vec<u32> = m.findings(&[EventKind::OutOfBounds]).iter().map(|f| f.anchor).collect();
    assert_eq!(anchors, vec![10, 11, 13]);
}

#[test]
fn returned_sentinels_reach_events() {
    let mut find = func("find", 1);
    find.facts.push(Fact::Returns { value: -1 });
    let mut count = func("count", 0);
    count.facts.push(Fact::Returns { value: 7 });
    let mut main = func("main", 0);
    main.targets = vec!["find".into(), "count".into()];
    main.calls = vec![call(0, vec![Arg::Unknown], true), call(1, vec![], true)];
    main.call_anchors = vec![1, 2];
    main.events = vec![
        Event {
            kind: EventKind::OutOfBounds,
            needs: vec![Need::Returns { site: 0, value: -1 }],
            name: "i".into(),
            anchor: 5,
        },
        Event {
            kind: EventKind::DivZero,
            needs: vec![Need::Returns { site: 1, value: 0 }],
            name: "n".into(),
            anchor: 6,
        },
    ];
    let mut m = Mock::new(vec![find, count, main]);
    let found = m.findings(&[EventKind::OutOfBounds, EventKind::DivZero]);
    assert_eq!(found.iter().map(|f| f.anchor).collect::<Vec<_>>(), vec![5]);
}

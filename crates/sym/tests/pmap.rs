//! Persistent maps behave like `BTreeMap`, are canonical, and keep old versions intact.

use std::collections::BTreeMap;

use tx0_sym::{Maps, PMap};
use tx0_testkit::{Gen, check};

fn key(g: &mut Gen) -> u32 {
    // Mostly small keys, sometimes large ones, so that prefixes both collide and differ in
    // the top bit.
    match g.below(4) {
        0 => u32::try_from(g.below(1 << 32)).unwrap_or(0),
        1 => u32::MAX - u32::try_from(g.below(16)).unwrap_or(0),
        _ => u32::try_from(g.below(64)).unwrap_or(0),
    }
}

fn contents(maps: &Maps<u32>, m: PMap<u32>) -> BTreeMap<u32, u32> {
    maps.iter(m).collect()
}

fn random_map(g: &mut Gen, maps: &mut Maps<u32>) -> (PMap<u32>, BTreeMap<u32, u32>) {
    let mut m = PMap::EMPTY;
    let mut model = BTreeMap::new();
    for _ in 0..g.below(40) {
        let k = key(g);
        if g.ratio(1, 5) {
            m = maps.remove(m, k);
            model.remove(&k);
        } else {
            let v = u32::try_from(g.below(4)).unwrap_or(0);
            m = maps.insert(m, k, v);
            model.insert(k, v);
        }
    }
    (m, model)
}

#[test]
fn operations_agree_with_btreemap() {
    check("pmap operations agree with BTreeMap", tx0_testkit::cases(2_000), |g| {
        let mut maps = Maps::new();
        let mut versions: Vec<(PMap<u32>, BTreeMap<u32, u32>)> = vec![(PMap::EMPTY, BTreeMap::new())];
        for _ in 0..g.below(60) {
            let (m, model) = versions[g.index(versions.len())].clone();
            let k = key(g);
            let mut model = model;
            let next = if g.ratio(1, 3) {
                model.remove(&k);
                (maps.remove(m, k), model)
            } else {
                let v = u32::try_from(g.below(8)).unwrap_or(0);
                model.insert(k, v);
                (maps.insert(m, k, v), model)
            };
            versions.push(next);
        }
        // Every version, old ones included, still has its contents.
        for (m, model) in &versions {
            assert_eq!(&contents(&maps, *m), model);
            assert_eq!(maps.len(*m), model.len());
            for k in model.keys().copied().chain([0, 1, 63, u32::MAX]) {
                assert_eq!(maps.get(*m, k), model.get(&k).copied(), "key {k}");
            }
        }
        // Equal contents are the same node.
        for (a, ma) in &versions {
            for (b, mb) in &versions {
                assert_eq!(a.ptr_eq(*b), ma == mb);
            }
        }
    });
}

#[test]
fn joins_and_unions_agree_with_btreemap() {
    check("pmap joins and unions agree with BTreeMap", tx0_testkit::cases(2_000), |g| {
        let mut maps = Maps::new();
        let (a, ma) = random_map(g, &mut maps);
        // Often derive b from a, so that the two share subtrees.
        let (b, mb) = if g.bool() {
            let mut b = a;
            let mut mb = ma.clone();
            for _ in 0..g.below(6) {
                let k = key(g);
                let v = u32::try_from(g.below(4)).unwrap_or(0);
                b = maps.insert(b, k, v);
                mb.insert(k, v);
            }
            (b, mb)
        } else {
            random_map(g, &mut maps)
        };
        // Join: keys in both, kept when the values agree or both are even, as max.
        let mut calls = 0;
        let joined = maps.join_with(a, b, &mut |_, x, y| {
            calls += 1;
            (x == y || (x % 2 == 0 && y % 2 == 0)).then_some(x.max(y))
        });
        let want: BTreeMap<u32, u32> = ma
            .iter()
            .filter_map(|(k, &x)| {
                let &y = mb.get(k)?;
                (x == y || (x % 2 == 0 && y % 2 == 0)).then_some((*k, x.max(y)))
            })
            .collect();
        assert_eq!(contents(&maps, joined), want);
        assert!(calls <= ma.len().min(mb.len()));
        // Union: keys in either, sums where both.
        let union = maps.union_with(a, b, &mut |_, x, y| if x == y { x } else { x + y });
        let mut want = ma.clone();
        for (k, &y) in &mb {
            want.entry(*k).and_modify(|x| *x = if *x == y { *x } else { *x + y }).or_insert(y);
        }
        assert_eq!(contents(&maps, union), want);
        // Joining a map with itself is the map, without a single call.
        let same = maps.join_with(a, a, &mut |_, _, _| panic!("equal maps need no combining"));
        assert!(same.ptr_eq(a));
        let same = maps.union_with(b, b, &mut |_, _, _| panic!("equal maps need no combining"));
        assert!(same.ptr_eq(b));
    });
}

#[test]
fn joining_forks_of_a_large_map_visits_only_the_difference() {
    let mut maps = Maps::new();
    let mut base = PMap::EMPTY;
    for k in 0..10_000u32 {
        base = maps.insert(base, k * 7, k);
    }
    let left = maps.insert(base, 70, 1);
    let right = maps.insert(base, 140, 2);
    let mut calls = 0;
    let joined = maps.join_with(left, right, &mut |_, x, y| {
        calls += 1;
        (x == y).then_some(x)
    });
    // Only the two changed keys meet `f`; the rest is shared.
    assert!(calls <= 2, "{calls} calls");
    assert_eq!(maps.len(joined), 9_998);
    assert_eq!(maps.get(joined, 70), None);
    assert_eq!(maps.get(joined, 77), Some(11));
}

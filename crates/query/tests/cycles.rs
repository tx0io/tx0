//! A cycle of queries is reported, never hangs, and is reported the same way whatever the
//! thread count, the schedule and the node through which it is entered.

mod common;

use std::panic::{self, AssertUnwindSafe};

use common::{Db, THREADS, message};
use tx0_fingerprint::{StableHash, StableHasher};
use tx0_query::{Cx, Durability, EngineConfig, Input, Query, Registry};
use tx0_testkit::{Rng, for_each_seed};

/// What one node reads: its successor on the cycle, if it is on the cycle, and other nodes that
/// are off the cycle and read nothing on it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Reads {
    next: Option<u32>,
    others: Vec<u32>,
    /// Read everything with one `get_all` instead of one `get` each.
    fan: bool,
}

impl StableHash for Reads {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write(&self.next);
        hasher.write(&self.others);
        hasher.write(&self.fan);
    }
}

struct Graph;
impl Input for Graph {
    const NAME: &'static str = "graph";
    type Key = u32;
    type Value = Reads;
}

struct Node;
impl Query for Node {
    const NAME: &'static str = "node";
    type Key = u32;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &u32) -> u64 {
        let reads = cx.input::<Graph>(key).expect("every node has reads");
        let keys: Vec<u32> = reads.others.iter().copied().chain(reads.next).collect();
        if reads.fan {
            cx.get_all::<Node>(&keys).iter().map(|v| **v).sum()
        } else {
            keys.iter().map(|k| *cx.get::<Node>(k)).sum()
        }
    }
}

/// Nodes `0..cycle_len` form the cycle; the nodes after them read only nodes after themselves.
fn random_graph(rng: &mut Rng) -> (u32, Vec<Reads>) {
    let cycle_len = 2 + u32::try_from(rng.below(5)).expect("small");
    let total = cycle_len + 1 + u32::try_from(rng.below(12)).expect("small");
    let graph = (0..total)
        .map(|node| {
            let first = (node + 1).max(cycle_len);
            let others = (0..rng.below(3))
                .filter(|_| first < total)
                .map(|_| first + u32::try_from(rng.below(u64::from(total - first))).expect("small"))
                .collect();
            Reads {
                next: (node < cycle_len).then_some((node + 1) % cycle_len),
                others,
                fan: rng.chance(1, 2),
            }
        })
        .collect();
    (cycle_len, graph)
}

fn report(config: EngineConfig, graph: &[Reads], entry: u32) -> String {
    let db = Db::with_config(config, Registry::new().input::<Graph>().query::<Node>());
    let mut edit = db.ws.edit();
    for (node, reads) in graph.iter().enumerate() {
        edit.set::<Graph>(u32::try_from(node).expect("small"), reads.clone(), Durability::Low);
    }
    edit.commit();
    let panic = panic::catch_unwind(AssertUnwindSafe(|| db.get::<Node>(&entry))).expect_err("a cycle");
    // The workspace stays usable: the nodes off the cycle compute.
    let last = u32::try_from(graph.len() - 1).expect("small");
    assert_eq!(*db.get::<Node>(&last), 0);
    message(panic.as_ref())
}

#[test]
fn cycle_reports_do_not_depend_on_threads_schedule_or_entry() {
    // Every thread on a cycle fails with the report; only other panics are worth printing.
    let print = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if !info.payload_as_str().is_some_and(|m| m.starts_with("query cycle")) {
            print(info);
        }
    }));
    for_each_seed(40, |seed| {
        let mut rng = Rng::new(seed);
        let (cycle_len, graph) = random_graph(&mut rng);
        let expected = report(EngineConfig::with_threads(1), &graph, 0);
        assert!(expected.starts_with("query cycle: node("), "{expected}");
        assert_eq!(expected.matches(" -> ").count(), cycle_len as usize, "{expected}");
        for threads in THREADS {
            let entry = u32::try_from(rng.below(u64::from(cycle_len))).expect("small");
            let config = EngineConfig { chaos: Some(seed), ..EngineConfig::with_threads(threads) };
            assert_eq!(report(config, &graph, entry), expected, "{threads} threads, entered at {entry}");
        }
    });
}

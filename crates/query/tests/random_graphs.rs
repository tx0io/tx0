//! The central property of the engine: after any sequence of edits, every query returns what
//! a computation from scratch returns, and the engine does exactly the work the frozen
//! single-threaded reference does, whatever the number of threads and the schedule.

mod common;
mod graph;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread;

use graph::{Case, Change, Model};
use tx0_query::{Durability, Engine, EngineConfig, Priority, Registry, Snapshot, Workspace};
use tx0_query_reference as reference_engine;
use tx0_testkit::{Rng, for_each_seed};

mod parallel {
    crate::graph::queries!(tx0_query);
}

mod reference {
    crate::graph::queries!(tx0_query_reference);
}

/// The same history, applied to the engine, the reference engine and the model.
struct Subjects {
    ws: Arc<Workspace>,
    reference: reference_engine::Db,
    model: Model,
}

impl Subjects {
    fn new(config: EngineConfig) -> Self {
        let registry = Registry::new()
            .input::<parallel::Leaf>()
            .input::<parallel::Defs>()
            .query::<parallel::Node>()
            .query::<parallel::All>();
        Self {
            ws: Engine::new(config, registry).workspace(),
            reference: reference_engine::Db::new(),
            model: Model { leaves: BTreeMap::new(), defs: Vec::new() },
        }
    }

    /// Applies the changes, as one edit of the engine.
    fn apply(&mut self, changes: &[Change]) {
        let mut edit = self.ws.edit();
        for change in changes {
            self.model.apply(change);
            match change.clone() {
                Change::SetLeaf(leaf, value, durability) => {
                    edit.set::<parallel::Leaf>(leaf, value, durability);
                    self.reference.set::<reference::Leaf>(leaf, value, to_reference(durability));
                }
                Change::RemoveLeaf(leaf) => {
                    edit.remove::<parallel::Leaf>(&leaf);
                    self.reference.remove::<reference::Leaf>(&leaf);
                }
                Change::SetDef(n, def, durability) => {
                    edit.set::<parallel::Defs>(n, def.clone(), durability);
                    self.reference.set::<reference::Defs>(n, def, to_reference(durability));
                }
            }
        }
        edit.commit();
    }

    /// Reads a random selection of nodes in a random way from all three, compares them and
    /// returns what the engine returned.
    fn check(&self, nodes: u32, rng: &mut Rng) -> Vec<u64> {
        let all = rng.chance(1, 4);
        let chosen: Vec<u32> = (0..nodes).filter(|_| all || rng.chance(1, 3)).collect();
        let mut memo = BTreeMap::new();
        let expected: Vec<(u64, Vec<u64>)> = chosen.iter().map(|&n| self.model.eval(n, &mut memo)).collect();
        let snapshot = self.ws.snapshot(Priority::Interactive);
        let mut trace = Vec::new();
        match rng.below(3) {
            0 => {
                let values = snapshot.run::<parallel::All>(&chosen).expect("not cancelled");
                let reference = self.reference.get::<reference::All>(&chosen);
                assert_eq!(*values, *reference, "all of {chosen:?}");
                trace.extend(values.iter());
            }
            1 => {
                for &node in &chosen {
                    trace.push(*snapshot.run::<parallel::Node>(&node).expect("not cancelled"));
                    self.reference.get::<reference::Node>(&node);
                }
            }
            _ => {
                let readers = 1 + rng.index(3);
                let values = read_concurrently(&snapshot, &chosen, readers);
                for &node in &chosen {
                    self.reference.get::<reference::Node>(&node);
                }
                trace.extend(values);
            }
        }
        for (i, &node) in chosen.iter().enumerate() {
            let emitted = snapshot.emitted::<parallel::Node>(&node).expect("not cancelled");
            assert_eq!(*self.reference.emitted::<reference::Node>(&node), *emitted, "emitted by node {node}");
            assert_eq!((trace[i], emitted.to_vec()), expected[i], "node {node}");
            trace.extend(emitted.iter());
        }
        let stats = self.ws.stats();
        let reference = self.reference.stats();
        assert_eq!((&stats.computed, &stats.reused), (&reference.computed, &reference.reused), "work done");
        trace.extend(stats.computed.values().chain(stats.reused.values()));
        trace
    }

    /// Recomputes every node in a frozen copy, which starts with no memoized results.
    fn check_from_scratch(&self, nodes: u32) {
        let frozen = self.ws.freeze().snapshot(Priority::Background);
        let mut memo = BTreeMap::new();
        for node in 0..nodes {
            assert_eq!(*frozen.run::<parallel::Node>(&node).unwrap(), self.model.eval(node, &mut memo).0);
        }
    }
}

/// Reads the nodes on a snapshot from several threads at once, each in its own order, and
/// returns the values in the order of `nodes`.
fn read_concurrently(snapshot: &Snapshot, nodes: &[u32], readers: usize) -> Vec<u64> {
    let results: Vec<Vec<u64>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..readers)
            .map(|reader| {
                scope.spawn(move || {
                    let mut order: Vec<usize> = (0..nodes.len()).collect();
                    order.rotate_left(reader * nodes.len() / readers);
                    let mut values = vec![0; nodes.len()];
                    for i in order {
                        values[i] = *snapshot.run::<parallel::Node>(&nodes[i]).expect("not cancelled");
                    }
                    values
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("reader")).collect()
    });
    assert!(results.windows(2).all(|w| w[0] == w[1]), "readers agree");
    results.into_iter().next().unwrap_or_default()
}

fn to_reference(durability: Durability) -> reference_engine::Durability {
    match durability {
        Durability::Low => reference_engine::Durability::Low,
        Durability::Medium => reference_engine::Durability::Medium,
        Durability::High => reference_engine::Durability::High,
    }
}

/// Runs one case and returns everything observable, for comparing runs.
fn run(seed: u64, config: EngineConfig) -> Vec<u64> {
    let mut rng = Rng::new(seed);
    let case = Case::generate(&mut rng, 40);
    let mut subjects = Subjects::new(config);
    subjects.apply(&case.initial);
    let mut trace = subjects.check(case.nodes, &mut rng);
    for changes in &case.steps {
        subjects.apply(changes);
        trace.extend(subjects.check(case.nodes, &mut rng));
        if rng.chance(1, 10) {
            subjects.check_from_scratch(case.nodes);
        }
    }
    trace
}

fn threads(n: usize) -> EngineConfig {
    EngineConfig::with_threads(n)
}

#[test]
fn incremental_equals_from_scratch_and_the_reference() {
    for_each_seed(200, |seed| {
        run(seed, threads(thread_count(seed)));
    });
}

#[test]
fn thread_count_and_schedule_do_not_change_anything() {
    for_each_seed(64, |seed| {
        let n = thread_count(seed);
        let perturbed = run(seed, EngineConfig { chaos: Some(seed), ..threads(n) });
        assert_eq!(perturbed, run(seed, threads(1)), "{n} threads with chaos");
    });
}

/// Each thread count in turn, so that every count is covered by a few seeds.
fn thread_count(seed: u64) -> usize {
    common::THREADS[usize::try_from(seed % 4).expect("small")]
}

//! Random acyclic graphs of queries over random inputs, the same for both engines.
//!
//! The graph itself is an input, so rewiring it is just another change. Values are kept small
//! so that equal results, and with them early cutoff, happen often. Nodes read their children
//! one by one or with one `get_all`, read the emitted items of other nodes, emit items of their
//! own and run out of steps now and then.

#![allow(clippy::cast_possible_truncation)]
#![allow(dead_code, reason = "test binaries use different parts")]

use std::collections::BTreeMap;

use tx0_fingerprint::{StableHash, StableHasher};
use tx0_query::Durability;
use tx0_testkit::Rng;

/// What one node reads and how it combines the values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Def {
    pub(crate) op: u8,
    pub(crate) leaves: Vec<u32>,
    pub(crate) nodes: Vec<u32>,
    /// Read `nodes` with one `get_all` call instead of one `get` each.
    pub(crate) fan: bool,
    /// Nodes whose emitted items are read.
    pub(crate) watch: Vec<u32>,
}

impl StableHash for Def {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write(&self.op);
        hasher.write(&self.leaves);
        hasher.write(&self.nodes);
        hasher.write(&self.fan);
        hasher.write(&self.watch);
    }
}

/// Small enough that some executions run out of steps.
pub(crate) const STEP_LIMIT: u64 = 24;

/// The value of a node whose budget ran out.
pub(crate) const EXHAUSTED: u64 = 7;

/// Defines the inputs and queries of the graph for the engine crate `$engine`, whose API has
/// the same shape in both crates.
macro_rules! queries {
    ($engine:ident) => {
        use std::sync::Arc;

        use $engine::{Cx, Input, Query};

        use crate::graph::{Def, EXHAUSTED, STEP_LIMIT, combine, emitted};

        pub(crate) struct Leaf;
        impl Input for Leaf {
            const NAME: &'static str = "leaf";
            type Key = u32;
            type Value = u64;
        }

        pub(crate) struct Defs;
        impl Input for Defs {
            const NAME: &'static str = "def";
            type Key = u32;
            type Value = Def;
        }

        pub(crate) struct Node;
        impl Query for Node {
            const NAME: &'static str = "node";
            const STEP_LIMIT: u64 = STEP_LIMIT;
            type Key = u32;
            type Value = u64;
            type Emit = u64;
            fn compute(cx: &Cx<'_>, key: &u32) -> u64 {
                let def = cx.input::<Defs>(key).expect("every node has a definition");
                // Reads are interleaved and may stop early, as real queries do.
                let mut values = Vec::new();
                for (i, leaf) in def.leaves.iter().enumerate() {
                    values.push(cx.input::<Leaf>(leaf).map_or(0, |v| *v));
                    if def.op == 4 && i == 0 && values[0] == 0 {
                        return 0;
                    }
                }
                if def.fan {
                    values.extend(cx.get_all::<Node>(&def.nodes).iter().map(|v| **v));
                } else {
                    values.extend(def.nodes.iter().map(|node| *cx.get::<Node>(node)));
                }
                values.extend(def.watch.iter().map(|node| cx.emitted::<Node>(node).iter().sum::<u64>()));
                if values.iter().any(|v| cx.steps().charge(*v).is_err()) {
                    return EXHAUSTED;
                }
                let value = combine(def.op, &values);
                for item in emitted(def.op, value) {
                    cx.emit(item);
                }
                value
            }
        }

        /// The values of many nodes, read with one `get_all`.
        pub(crate) struct All;
        impl Query for All {
            const NAME: &'static str = "all";
            type Key = Vec<u32>;
            type Value = Vec<u64>;
            type Emit = ();
            fn compute(cx: &Cx<'_>, nodes: &Vec<u32>) -> Vec<u64> {
                cx.get_all::<Node>(nodes).iter().map(|v: &Arc<u64>| **v).collect()
            }
        }
    };
}

pub(crate) use queries;

pub(crate) fn combine(op: u8, values: &[u64]) -> u64 {
    match op {
        0 => values.iter().fold(0, |a, v| a.wrapping_add(*v)),
        1 => values.iter().copied().max().unwrap_or(0),
        2 => values.iter().fold(0, |a, v| a ^ v),
        3 => values.iter().sum::<u64>() % 3,
        _ => values.iter().fold(1u64, |a, v| a.wrapping_mul(v | 1)) % 5,
    }
}

pub(crate) fn emitted(op: u8, value: u64) -> Vec<u64> {
    match op {
        0 | 2 => vec![value % 3],
        3 => vec![1; (value % 3) as usize],
        _ => Vec::new(),
    }
}

/// Inputs as plain data, evaluated without any caching.
#[derive(Clone, Debug)]
pub(crate) struct Model {
    pub(crate) leaves: BTreeMap<u32, u64>,
    pub(crate) defs: Vec<Def>,
}

pub(crate) type Results = BTreeMap<u32, (u64, Vec<u64>)>;

impl Model {
    pub(crate) fn eval(&self, node: u32, memo: &mut Results) -> (u64, Vec<u64>) {
        if let Some(result) = memo.get(&node) {
            return result.clone();
        }
        let result = self.eval_uncached(node, memo);
        memo.insert(node, result.clone());
        result
    }

    fn eval_uncached(&self, node: u32, memo: &mut Results) -> (u64, Vec<u64>) {
        let def = &self.defs[node as usize];
        let mut values = Vec::new();
        for (i, leaf) in def.leaves.iter().enumerate() {
            values.push(self.leaves.get(leaf).copied().unwrap_or(0));
            if def.op == 4 && i == 0 && values[0] == 0 {
                return (0, Vec::new());
            }
        }
        values.extend(def.nodes.iter().map(|&n| self.eval(n, memo).0));
        values.extend(def.watch.iter().map(|&n| self.eval(n, memo).1.iter().sum::<u64>()));
        if values.iter().sum::<u64>() > STEP_LIMIT {
            return (EXHAUSTED, Vec::new());
        }
        let value = combine(def.op, &values);
        (value, emitted(def.op, value))
    }
}

/// One change of an input.
#[derive(Clone, Debug)]
pub(crate) enum Change {
    SetLeaf(u32, u64, Durability),
    RemoveLeaf(u32),
    SetDef(u32, Def, Durability),
}

/// A random graph and a random history of changes to it.
#[derive(Debug)]
pub(crate) struct Case {
    pub(crate) nodes: u32,
    pub(crate) initial: Vec<Change>,
    /// Batches of changes, each committed as one edit.
    pub(crate) steps: Vec<Vec<Change>>,
}

impl Case {
    pub(crate) fn generate(rng: &mut Rng, steps: usize) -> Self {
        let nodes = 1 + rng.below(40) as u32;
        let leaves = 1 + rng.below(10) as u32;
        let mut defs: Vec<Def> = (0..nodes).map(|n| random_def(rng, n, leaves)).collect();
        let mut initial: Vec<Change> =
            (0..leaves).map(|leaf| Change::SetLeaf(leaf, rng.below(4), random_durability(rng))).collect();
        initial.extend(
            defs.iter().enumerate().map(|(n, def)| Change::SetDef(n as u32, def.clone(), Durability::Medium)),
        );
        let steps = (0..steps)
            .map(|_| {
                (0..=rng.below(3))
                    .map(|_| match rng.below(7) {
                        0 | 1 => Change::SetLeaf(
                            rng.below(u64::from(leaves)) as u32,
                            rng.below(4),
                            random_durability(rng),
                        ),
                        2 => Change::RemoveLeaf(rng.below(u64::from(leaves)) as u32),
                        kind => {
                            let n = rng.below(u64::from(nodes)) as u32;
                            let def = &mut defs[n as usize];
                            match kind {
                                3 => *def = random_def(rng, n, leaves),
                                4 => def.op = rng.below(5) as u8,
                                5 => def.fan = !def.fan,
                                _ => {}
                            }
                            Change::SetDef(n, def.clone(), random_durability(rng).max(Durability::Medium))
                        }
                    })
                    .collect()
            })
            .collect();
        Self { nodes, initial, steps }
    }
}

impl Model {
    pub(crate) fn apply(&mut self, change: &Change) {
        match change {
            Change::SetLeaf(leaf, value, _) => {
                self.leaves.insert(*leaf, *value);
            }
            Change::RemoveLeaf(leaf) => {
                self.leaves.remove(leaf);
            }
            Change::SetDef(n, def, _) => {
                let n = *n as usize;
                if self.defs.len() <= n {
                    self.defs.resize(n + 1, def.clone());
                }
                self.defs[n] = def.clone();
            }
        }
    }
}

fn random_def(rng: &mut Rng, node: u32, leaves: u32) -> Def {
    let below = |rng: &mut Rng| rng.below(u64::from(node)) as u32;
    let nodes = if node == 0 { Vec::new() } else { (0..rng.below(4)).map(|_| below(rng)).collect() };
    let watch = if node == 0 { Vec::new() } else { (0..rng.below(2)).map(|_| below(rng)).collect() };
    let leaves = (0..rng.below(4)).map(|_| rng.below(u64::from(leaves)) as u32).collect();
    Def { op: rng.below(5) as u8, leaves, nodes, fan: rng.chance(1, 2), watch }
}

fn random_durability(rng: &mut Rng) -> Durability {
    *rng.pick(&[Durability::Low, Durability::Low, Durability::Medium, Durability::High])
}

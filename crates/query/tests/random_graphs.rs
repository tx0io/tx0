//! The central property of the engine: after any sequence of input changes, every query
//! returns what a computation from scratch returns.
//!
//! Each case builds a random acyclic graph of queries over random inputs. The graph itself
//! is an input, so rewiring it is just another change. Values are kept small so that equal
//! results, and with them early cutoff, happen often.

#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeMap;

use tx0_fingerprint::{StableHash, StableHasher};
use tx0_query::{Db, Input, Query};
use tx0_testkit::{Rng, for_each_seed};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Def {
    op: u8,
    nodes: Vec<u32>,
    leaves: Vec<u32>,
}

impl StableHash for Def {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write(&self.op);
        hasher.write(&self.nodes);
        hasher.write(&self.leaves);
    }
}

struct Leaf;
impl Input for Leaf {
    const NAME: &'static str = "leaf";
    type Key = u32;
    type Value = u64;
}

struct Defs;
impl Input for Defs {
    const NAME: &'static str = "def";
    type Key = u32;
    type Value = Def;
}

struct Node;
impl Query for Node {
    const NAME: &'static str = "node";
    type Key = u32;
    type Value = u64;
    fn compute(db: &Db, key: &u32) -> u64 {
        let def = db.input::<Defs>(key).expect("every node has a definition");
        // Reads are interleaved and may stop early, as real queries do.
        let mut values = Vec::new();
        for (i, leaf) in def.leaves.iter().enumerate() {
            values.push(db.input::<Leaf>(leaf).unwrap_or(0));
            if def.op == 4 && i == 0 && values[0] == 0 {
                return 0;
            }
        }
        for node in &def.nodes {
            values.push(db.get::<Node>(node));
        }
        combine(def.op, &values)
    }
}

fn combine(op: u8, values: &[u64]) -> u64 {
    match op {
        0 => values.iter().fold(0, |a, v| a.wrapping_add(*v)),
        1 => values.iter().copied().max().unwrap_or(0),
        2 => values.iter().fold(0, |a, v| a ^ v),
        3 => values.iter().sum::<u64>() % 3,
        _ => values.iter().fold(1u64, |a, v| a.wrapping_mul(v | 1)) % 5,
    }
}

#[derive(Clone)]
struct Model {
    leaves: BTreeMap<u32, u64>,
    defs: Vec<Def>,
}

impl Model {
    fn eval(&self, node: u32, memo: &mut BTreeMap<u32, u64>) -> u64 {
        if let Some(&v) = memo.get(&node) {
            return v;
        }
        let def = &self.defs[node as usize];
        let mut values = Vec::new();
        for (i, leaf) in def.leaves.iter().enumerate() {
            values.push(self.leaves.get(leaf).copied().unwrap_or(0));
            if def.op == 4 && i == 0 && values[0] == 0 {
                memo.insert(node, 0);
                return 0;
            }
        }
        for &n in &def.nodes {
            values.push(self.eval(n, memo));
        }
        let v = combine(def.op, &values);
        memo.insert(node, v);
        v
    }
}

fn random_def(rng: &mut Rng, node: u32, leaves: u32) -> Def {
    let nodes = (0..rng.below(4)).filter(|_| node > 0).map(|_| rng.below(u64::from(node)) as u32).collect();
    let leaves = (0..rng.below(4)).map(|_| rng.below(u64::from(leaves)) as u32).collect();
    Def { op: rng.below(5) as u8, nodes, leaves }
}

fn check(db: &Db, model: &Model, rng: &mut Rng) {
    let mut memo = BTreeMap::new();
    let all = rng.chance(1, 4);
    for node in 0..model.defs.len() as u32 {
        if all || rng.chance(1, 3) {
            assert_eq!(db.get::<Node>(&node), model.eval(node, &mut memo), "node {node}");
        }
    }
}

/// Runs one case and returns a trace of everything observable, for the determinism test.
fn run(seed: u64) -> Vec<u64> {
    let mut rng = Rng::new(seed);
    let node_count = 1 + rng.below(40) as u32;
    let leaf_count = 1 + rng.below(10) as u32;
    let mut model = Model {
        leaves: (0..leaf_count).map(|l| (l, rng.below(4))).collect(),
        defs: (0..node_count).map(|n| random_def(&mut rng, n, leaf_count)).collect(),
    };
    let mut db = Db::new();
    for (&leaf, &value) in &model.leaves {
        db.set::<Leaf>(leaf, value);
    }
    for (n, def) in model.defs.iter().enumerate() {
        db.set::<Defs>(n as u32, def.clone());
    }

    let mut trace = Vec::new();
    check(&db, &model, &mut rng);
    for _ in 0..60 {
        let changes = 1 + rng.below(3);
        for _ in 0..changes {
            match rng.below(6) {
                0 | 1 => {
                    let leaf = rng.below(u64::from(leaf_count)) as u32;
                    let value = rng.below(4);
                    model.leaves.insert(leaf, value);
                    db.set::<Leaf>(leaf, value);
                }
                2 => {
                    let leaf = rng.below(u64::from(leaf_count)) as u32;
                    model.leaves.remove(&leaf);
                    db.remove::<Leaf>(leaf);
                }
                3 => {
                    let n = rng.below(u64::from(node_count)) as u32;
                    let def = random_def(&mut rng, n, leaf_count);
                    model.defs[n as usize] = def.clone();
                    db.set::<Defs>(n, def);
                }
                4 => {
                    let n = rng.below(u64::from(node_count)) as usize;
                    model.defs[n].op = rng.below(5) as u8;
                    db.set::<Defs>(n as u32, model.defs[n].clone());
                }
                _ => {
                    let n = rng.below(u64::from(node_count)) as u32;
                    db.set::<Defs>(n, model.defs[n as usize].clone());
                }
            }
        }
        check(&db, &model, &mut rng);
        let stats = db.stats();
        trace.extend([db.revision().get(), stats.computed("node"), stats.reused("node")]);
    }
    trace
}

#[test]
fn incremental_equals_from_scratch() {
    for_each_seed(300, |seed| {
        run(seed);
    });
}

#[test]
fn identical_runs_do_identical_work() {
    for_each_seed(30, |seed| assert_eq!(run(seed), run(seed)));
}

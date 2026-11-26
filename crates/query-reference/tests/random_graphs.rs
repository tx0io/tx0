//! The central property of the engine: after any sequence of input changes, every query
//! returns what a computation from scratch returns.
//!
//! Each case builds a random acyclic graph of queries over random inputs. The graph itself
//! is an input, so rewiring it is just another change. Values are kept small so that equal
//! results, and with them early cutoff, happen often.

#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeMap;

use tx0_fingerprint::{StableHash, StableHasher};
use tx0_query_reference::{Cx, Db, Durability, Input, Query};
use tx0_testkit::{Rng, for_each_seed};

/// What one node reads and how it combines the values.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Def {
    op: u8,
    leaves: Vec<u32>,
    nodes: Vec<u32>,
    /// Read `nodes` with one `get_all` call instead of one `get` each.
    fan: bool,
    /// Nodes whose emitted items are read.
    watch: Vec<u32>,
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

/// Small enough that some executions run out of steps.
const STEP_LIMIT: u64 = 24;

/// The value of a node whose budget ran out.
const EXHAUSTED: u64 = 7;

struct Node;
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

fn combine(op: u8, values: &[u64]) -> u64 {
    match op {
        0 => values.iter().fold(0, |a, v| a.wrapping_add(*v)),
        1 => values.iter().copied().max().unwrap_or(0),
        2 => values.iter().fold(0, |a, v| a ^ v),
        3 => values.iter().sum::<u64>() % 3,
        _ => values.iter().fold(1u64, |a, v| a.wrapping_mul(v | 1)) % 5,
    }
}

fn emitted(op: u8, value: u64) -> Vec<u64> {
    match op {
        0 | 2 => vec![value % 3],
        3 => vec![1; (value % 3) as usize],
        _ => Vec::new(),
    }
}

/// Inputs as plain data, evaluated without any caching.
#[derive(Clone)]
struct Model {
    leaves: BTreeMap<u32, u64>,
    defs: Vec<Def>,
}

impl Model {
    fn eval(&self, node: u32, memo: &mut BTreeMap<u32, (u64, Vec<u64>)>) -> (u64, Vec<u64>) {
        if let Some(result) = memo.get(&node) {
            return result.clone();
        }
        let result = self.eval_uncached(node, memo);
        memo.insert(node, result.clone());
        result
    }

    fn eval_uncached(&self, node: u32, memo: &mut BTreeMap<u32, (u64, Vec<u64>)>) -> (u64, Vec<u64>) {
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

fn check(db: &Db, model: &Model, rng: &mut Rng) {
    let mut memo = BTreeMap::new();
    let all = rng.chance(1, 4);
    for node in 0..model.defs.len() as u32 {
        if all || rng.chance(1, 3) {
            let (value, emitted) = model.eval(node, &mut memo);
            assert_eq!(*db.get::<Node>(&node), value, "node {node}");
            assert_eq!(*db.emitted::<Node>(&node), emitted, "emitted by node {node}");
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
        db.set::<Leaf>(leaf, value, random_durability(&mut rng));
    }
    for (n, def) in model.defs.iter().enumerate() {
        db.set::<Defs>(n as u32, def.clone(), Durability::Medium);
    }

    let mut trace = Vec::new();
    check(&db, &model, &mut rng);
    for _ in 0..60 {
        let changes = 1 + rng.below(3);
        for _ in 0..changes {
            match rng.below(7) {
                0 | 1 => {
                    let leaf = rng.below(u64::from(leaf_count)) as u32;
                    let value = rng.below(4);
                    model.leaves.insert(leaf, value);
                    db.set::<Leaf>(leaf, value, random_durability(&mut rng));
                }
                2 => {
                    let leaf = rng.below(u64::from(leaf_count)) as u32;
                    model.leaves.remove(&leaf);
                    db.remove::<Leaf>(&leaf);
                }
                3 => {
                    let n = rng.below(u64::from(node_count)) as u32;
                    let def = random_def(&mut rng, n, leaf_count);
                    model.defs[n as usize] = def.clone();
                    db.set::<Defs>(n, def, Durability::Medium);
                }
                4 => {
                    let n = rng.below(u64::from(node_count)) as usize;
                    model.defs[n].op = rng.below(5) as u8;
                    db.set::<Defs>(n as u32, model.defs[n].clone(), Durability::Medium);
                }
                5 => {
                    let n = rng.below(u64::from(node_count)) as usize;
                    model.defs[n].fan = !model.defs[n].fan;
                    db.set::<Defs>(n as u32, model.defs[n].clone(), Durability::Medium);
                }
                _ => {
                    let n = rng.below(u64::from(node_count)) as u32;
                    db.set::<Defs>(n, model.defs[n as usize].clone(), Durability::Medium);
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

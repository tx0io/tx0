//! Which values are still needed: liveness at block boundaries, and values that are never
//! needed at all.
//!
//! A value is needed if an instruction or terminator reads it, or if it is passed to a
//! block parameter that is needed. Arguments for parameters that nothing reads are not
//! uses, so a value that only circulates through the parameters of a loop is dead.

use tx0_ir::{BlockId, Body};

use crate::graph::Incoming;
use crate::solver::{Analysis, Direction, Lattice, Limits, Results, solve};

/// A set of small numbers.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct BitSet(Vec<u64>);

impl BitSet {
    #[must_use]
    pub fn new(len: usize) -> Self {
        Self(vec![0; len.div_ceil(64)])
    }

    #[must_use]
    pub fn contains(&self, i: usize) -> bool {
        self.0.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }

    pub fn insert(&mut self, i: usize) -> bool {
        let word = &mut self.0[i / 64];
        let bit = 1 << (i % 64);
        let new = *word & bit == 0;
        *word |= bit;
        new
    }

    pub fn remove(&mut self, i: usize) {
        if let Some(word) = self.0.get_mut(i / 64) {
            *word &= !(1 << (i % 64));
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0
            .iter()
            .enumerate()
            .flat_map(|(w, &word)| (0..64).filter(move |b| word & (1 << b) != 0).map(move |b| w * 64 + b))
    }
}

impl Lattice for BitSet {
    fn join(&mut self, other: &Self) -> bool {
        let mut changed = false;
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            let joined = *a | b;
            changed |= joined != *a;
            *a = joined;
        }
        changed
    }
}

/// Liveness of values, solved backward. The state at the start of a block still contains
/// those of its parameters that are needed; edges turn them into their arguments.
#[derive(Debug, Default)]
pub struct Liveness;

impl Analysis for Liveness {
    type State = BitSet;
    const DIRECTION: Direction = Direction::Backward;

    fn bottom(&self, body: &Body) -> BitSet {
        BitSet::new(body.values.len())
    }

    fn boundary(&self, body: &Body) -> BitSet {
        BitSet::new(body.values.len())
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut BitSet) {
        let id = block;
        let block = body.block(id);
        if let tx0_ir::Terminator::Call { call, .. } = &block.term {
            // Results are defined in the successor; nothing before the call needs them.
            for dst in body.list(call.dsts) {
                state.remove(dst.index());
            }
        }
        body.term_uses(&block.term, |v| {
            state.insert(v.index());
        });
        for inst in body.insts_of(id).iter().rev() {
            for dst in body.defs(inst) {
                state.remove(dst.index());
            }
            body.uses(inst, |v| {
                state.insert(v.index());
            });
        }
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &BitSet) -> Option<BitSet> {
        let (edge, kind) = body.block(from).term.edge(edge)?;
        // The edge assigns all parameters at once: an argument may be another parameter of
        // the target, as when a loop swaps two variables, so no parameter is removed after
        // an argument was added.
        let mut out = state.clone();
        for &param in body.params_of(edge.block) {
            out.remove(param.index());
        }
        for (param, arg) in body.bindings(edge, kind) {
            if state.contains(param.index()) {
                out.insert(arg.index());
            }
        }
        if let tx0_ir::Terminator::Call { call, .. } = &body.block(from).term {
            for dst in body.list(call.dsts) {
                out.remove(dst.index());
            }
        }
        Some(out)
    }
}

/// The values live at the start (including needed parameters) and at the end of every
/// block.
#[must_use]
pub fn liveness(body: &Body, limits: Limits) -> Results<BitSet> {
    solve(&Liveness, body, limits)
}

/// Whether each value is needed anywhere in the body.
#[must_use]
pub fn needed_values(body: &Body) -> Vec<bool> {
    let mut needed = vec![false; body.values.len()];
    let mut pending = Vec::new();
    let need = |v: tx0_ir::ValueId, needed: &mut Vec<bool>, pending: &mut Vec<tx0_ir::ValueId>| {
        if !needed[v.index()] {
            needed[v.index()] = true;
            pending.push(v);
        }
    };
    for inst in &body.insts {
        body.uses(inst, |v| need(v, &mut needed, &mut pending));
    }
    for block in &body.blocks {
        body.term_uses(&block.term, |v| need(v, &mut needed, &mut pending));
    }
    if pending.is_empty() {
        return needed;
    }
    // Each parameter is needed once, so each list of arguments is walked once.
    let incoming = Incoming::new(body);
    while let Some(v) = pending.pop() {
        for &arg in incoming.of(v) {
            need(arg, &mut needed, &mut pending);
        }
    }
    needed
}

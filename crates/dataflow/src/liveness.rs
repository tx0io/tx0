//! Which values are still needed: liveness at block boundaries, and values that are never
//! needed at all.
//!
//! A value is needed if an instruction or terminator reads it, or if it is passed to a
//! block parameter that is needed. Arguments for parameters that nothing reads are not
//! uses, so a value that only circulates through the parameters of a loop is dead.

use tx0_ir::{BlockId, Body, EdgeKind, ValueId};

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
        let block = body.block(block);
        if let tx0_ir::Terminator::Call { call, .. } = &block.term {
            // Results are defined in the successor; nothing before the call needs them.
            for dst in &call.dsts {
                state.remove(dst.index());
            }
        }
        block.term.uses(|v| {
            state.insert(v.index());
        });
        for inst in block.insts.iter().rev() {
            if let Some(dst) = inst.def() {
                state.remove(dst.index());
            }
            inst.uses(|v| {
                state.insert(v.index());
            });
        }
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &BitSet) -> Option<BitSet> {
        let (edge, kind) = body.block(from).term.edges().nth(edge)?;
        let params = &body.block(edge.block).params;
        let offset = usize::from(kind == EdgeKind::Unwind);
        let mut out = state.clone();
        for (i, &param) in params.iter().enumerate() {
            out.remove(param.index());
            if i >= offset && state.contains(param.index()) {
                out.insert(edge.args[i - offset].index());
            }
        }
        if let tx0_ir::Terminator::Call { call, .. } = &body.block(from).term {
            for dst in &call.dsts {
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
    // For each parameter, the arguments passed to it.
    let mut incoming: Vec<Vec<ValueId>> = vec![Vec::new(); body.values.len()];
    let mut pending = Vec::new();
    let need = |v: ValueId, needed: &mut Vec<bool>, pending: &mut Vec<ValueId>| {
        if !needed[v.index()] {
            needed[v.index()] = true;
            pending.push(v);
        }
    };
    for block in &body.blocks {
        for inst in &block.insts {
            inst.uses(|v| need(v, &mut needed, &mut pending));
        }
        block.term.uses(|v| need(v, &mut needed, &mut pending));
        for (edge, kind) in block.term.edges() {
            let offset = usize::from(kind == EdgeKind::Unwind);
            let params = &body.block(edge.block).params;
            for (i, &arg) in edge.args.iter().enumerate() {
                incoming[params[i + offset].index()].push(arg);
            }
        }
    }
    while let Some(v) = pending.pop() {
        for arg in std::mem::take(&mut incoming[v.index()]) {
            need(arg, &mut needed, &mut pending);
        }
    }
    needed
}

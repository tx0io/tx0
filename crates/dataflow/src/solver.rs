//! A worklist solver for dataflow analyses over the blocks of a body.

use std::cell::RefCell;

use tx0_ir::{BlockId, Body};

use crate::graph::Preds;

/// The facts at one point of a body. Joining must be commutative, associative and
/// idempotent, and the facts must form a lattice of finite height, or the analysis must
/// widen; the solver stops after a bounded number of steps either way.
pub trait Lattice: Clone + PartialEq {
    /// Joins `other` into `self` and tells whether `self` changed.
    fn join(&mut self, other: &Self) -> bool;

    /// Like [`Lattice::join`], but used once a block has been visited more often than
    /// [`Limits::widen_after`], so that an analysis over an infinite lattice can jump
    /// ahead and terminate. By default it joins.
    fn widen(&mut self, other: &Self) -> bool {
        self.join(other)
    }

    /// The work of carrying this state through one instruction, in units of the budget of
    /// the file (see `tx0_budget`), where a small state is one unit. States whose cost grows
    /// with what they hold, such as sets of facts per path, say so here, so that a function
    /// with large states runs out of the budget at the work it does rather than at the
    /// number of its visits.
    fn weight(&self) -> u32 {
        1
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    /// Facts flow from the entry along edges.
    Forward,
    /// Facts flow from the exits against edges.
    Backward,
}

/// A dataflow analysis: its facts, its direction and how blocks and edges change facts.
pub trait Analysis {
    type State: Lattice;
    const DIRECTION: Direction;

    /// The facts before anything reaches a block.
    fn bottom(&self, body: &Body) -> Self::State;

    /// The facts at the start of the entry block (forward), or at the end of every block
    /// without successors (backward).
    fn boundary(&self, body: &Body) -> Self::State;

    /// Applies a block: forward from its start to its end, backward from its end to its
    /// start.
    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut Self::State);

    /// The facts carried along the `edge`th edge of `from`, in the order of
    /// [`Terminator::edges`](tx0_ir::Terminator::edges). `state` is the state at the end
    /// of `from` (forward) or at the start of the edge's target (backward). `None` means
    /// the edge carries nothing, as when its condition cannot hold.
    fn transfer_edge(
        &self,
        body: &Body,
        from: BlockId,
        edge: usize,
        state: &Self::State,
    ) -> Option<Self::State> {
        let _ = (body, from, edge);
        Some(state.clone())
    }

    /// Whether [`Results::end`] keeps the facts at the end of `block` of a forward
    /// analysis; else it holds [`Analysis::bottom`] there. The solver never reads them, so
    /// an analysis that needs them only for some blocks, such as those that return, saves
    /// the memory of all others, which for a body of thousands of blocks is most of it.
    fn keeps_end(&self, body: &Body, block: BlockId) -> bool {
        let _ = (body, block);
        true
    }
}

/// Bounds on the work of one analysis of one body, counted in steps, never in time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Transfer steps: one per block visit and one per instruction in it.
    pub steps: u64,
    /// Visits of a block after which incoming facts are widened rather than joined.
    pub widen_after: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self { steps: 200_000, widen_after: 3 }
    }
}

/// The facts at the start and at the end of every block.
#[derive(Clone, Debug, PartialEq)]
pub struct Results<S> {
    pub start: Vec<S>,
    pub end: Vec<S>,
    /// Whether the solver reached a fixed point within its limits. If not, the facts are
    /// not sound and must be treated as unknown.
    pub complete: bool,
    pub steps: u64,
}

/// Solves an analysis in the default order: reverse postorder for forward analyses,
/// postorder for backward ones. Blocks of a finished body are numbered in reverse
/// postorder, so this is the order of block numbers, or its reverse.
pub fn solve<A: Analysis>(analysis: &A, body: &Body, limits: Limits) -> Results<A::State> {
    // A solve inside an analysis finds the buffers taken and starts with empty ones.
    let mut scratch = SCRATCH.with(RefCell::take);
    let n = u32::try_from(body.blocks.len()).unwrap_or(u32::MAX);
    let mut priority = std::mem::take(&mut scratch.priority);
    priority.clear();
    match A::DIRECTION {
        Direction::Forward => priority.extend(0..n),
        Direction::Backward => priority.extend((0..n).rev()),
    }
    let results = solve_with(analysis, body, limits, &priority, &mut scratch);
    scratch.priority = priority;
    SCRATCH.with(|cell| cell.replace(scratch));
    results
}

/// Solves an analysis, taking blocks from the worklist by the lowest `priority[block]`.
/// For an analysis that does not widen, the result does not depend on the order; tests
/// use this to check that.
///
/// # Panics
///
/// If `priority` does not give every block a distinct number.
pub fn solve_in_order<A: Analysis>(
    analysis: &A,
    body: &Body,
    limits: Limits,
    priority: &[u32],
) -> Results<A::State> {
    solve_with(analysis, body, limits, priority, &mut Scratch::default())
}

/// The buffers of the solver, kept per thread so that solving many small bodies does not
/// allocate them again for each.
#[derive(Default)]
struct Scratch {
    priority: Vec<u32>,
    by_priority: Vec<u32>,
    visits: Vec<u32>,
    reached: Vec<bool>,
    worklist: Worklist,
    preds: Preds,
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default());
}

/// A set of priorities that gives back the lowest first, as a bit set.
#[derive(Default)]
struct Worklist {
    words: Vec<u64>,
    /// No word before this one has a bit set.
    low: usize,
}

impl Worklist {
    fn reset(&mut self, n: usize) {
        self.words.clear();
        self.words.resize(n.div_ceil(64), 0);
        self.low = self.words.len();
    }

    fn insert(&mut self, p: u32) {
        let word = p as usize / 64;
        self.words[word] |= 1 << (p % 64);
        self.low = self.low.min(word);
    }

    fn pop_first(&mut self) -> Option<u32> {
        while self.low < self.words.len() {
            let word = self.words[self.low];
            if word != 0 {
                let bit = word.trailing_zeros();
                self.words[self.low] &= !(1 << bit);
                return Some(u32::try_from(self.low * 64).unwrap_or(u32::MAX) + bit);
            }
            self.low += 1;
        }
        None
    }
}

fn solve_with<A: Analysis>(
    analysis: &A,
    body: &Body,
    limits: Limits,
    priority: &[u32],
    scratch: &mut Scratch,
) -> Results<A::State> {
    let n = body.blocks.len();
    assert_eq!(priority.len(), n, "one priority per block");
    let Scratch { by_priority, visits, reached, worklist, preds, .. } = scratch;
    by_priority.clear();
    by_priority.resize(n, u32::MAX);
    for (block, &p) in priority.iter().enumerate() {
        let slot = by_priority.get_mut(p as usize).expect("priorities are block numbers");
        assert_eq!(*slot, u32::MAX, "priorities are distinct");
        *slot = u32::try_from(block).unwrap_or(u32::MAX);
    }
    let bottom = analysis.bottom(body);
    let mut start = vec![bottom.clone(); n];
    let mut end = vec![bottom; n];
    visits.clear();
    visits.resize(n, 0);
    reached.clear();
    reached.resize(n, false);
    worklist.reset(n);
    match A::DIRECTION {
        Direction::Forward => {
            if n > 0 {
                start[0] = analysis.boundary(body);
                reached[0] = true;
                worklist.insert(priority[0]);
            }
        }
        Direction::Backward => {
            // Distinct predecessors, in block order.
            preds.compute(body);
            for id in body.block_ids() {
                if body.block(id).term.successors().next().is_none() {
                    end[id.index()] = analysis.boundary(body);
                }
                reached[id.index()] = true;
                worklist.insert(priority[id.index()]);
            }
        }
    }
    let mut steps = 0u64;
    while let Some(p) = worklist.pop_first() {
        let block = BlockId(by_priority[p as usize]);
        let index = block.index();
        let visit = 1 + body.block(block).len;
        let state = match A::DIRECTION {
            Direction::Forward => &start[index],
            Direction::Backward => &end[index],
        };
        // The solver's own limit counts visits; the budget of the file counts their work.
        tx0_budget::step(visit.saturating_mul(state.weight()));
        steps += u64::from(visit);
        if steps > limits.steps {
            return Results { start, end, complete: false, steps };
        }
        visits[index] = visits[index].saturating_add(1);
        match A::DIRECTION {
            Direction::Forward => {
                let mut state = start[index].clone();
                analysis.transfer_block(body, block, &mut state);
                for (i, (edge, _)) in body.block(block).term.edges().enumerate() {
                    let Some(carried) = analysis.transfer_edge(body, block, i, &state) else { continue };
                    let target = edge.block.index();
                    let changed = if !reached[target] {
                        reached[target] = true;
                        start[target] = carried;
                        true
                    } else if visits[target] >= limits.widen_after {
                        start[target].widen(&carried)
                    } else {
                        start[target].join(&carried)
                    };
                    if changed {
                        worklist.insert(priority[target]);
                    }
                }
                if analysis.keeps_end(body, block) {
                    end[index] = state;
                }
            }
            Direction::Backward => {
                let mut state = end[index].clone();
                analysis.transfer_block(body, block, &mut state);
                for &(pred, i) in preds.edges_into(block) {
                    let target = pred.index();
                    let Some(carried) = analysis.transfer_edge(body, pred, i as usize, &state) else {
                        continue;
                    };
                    let changed = if visits[target] >= limits.widen_after {
                        end[target].widen(&carried)
                    } else {
                        end[target].join(&carried)
                    };
                    if changed {
                        worklist.insert(priority[target]);
                    }
                }
                start[index] = state;
            }
        }
    }
    Results { start, end, complete: true, steps }
}

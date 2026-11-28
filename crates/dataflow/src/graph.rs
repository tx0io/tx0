//! Dense views of a body's graph: predecessors, and where edge arguments go.

use tx0_ir::{BlockId, Body, EdgeKind, ValueId};

/// The distinct predecessors of every block, in block order, as ranges of one array.
#[derive(Debug, Default)]
pub(crate) struct Preds {
    start: Vec<u32>,
    preds: Vec<BlockId>,
}

impl Preds {
    pub(crate) fn new(body: &Body) -> Self {
        let mut preds = Self::default();
        preds.compute(body);
        preds
    }

    /// Recomputes for `body`, keeping the buffers.
    pub(crate) fn compute(&mut self, body: &Body) {
        let n = body.blocks.len();
        self.start.clear();
        self.start.resize(n + 1, 0);
        // Several edges from one block to the same target count once. The last block that
        // reached each target is kept, so a switch of k arms costs k steps, not k^2 as when
        // each arm is compared with the arms before it.
        let mut last = vec![u32::MAX; n];
        let distinct = |last: &mut [u32], id: BlockId, f: &mut dyn FnMut(BlockId)| {
            for succ in body.block(id).term.successors() {
                if last[succ.index()] != id.0 {
                    last[succ.index()] = id.0;
                    f(succ);
                }
            }
        };
        for id in body.block_ids() {
            distinct(&mut last, id, &mut |succ| self.start[succ.index() + 1] += 1);
        }
        for i in 0..n {
            self.start[i + 1] += self.start[i];
        }
        self.preds.clear();
        self.preds.resize(self.start[n] as usize, BlockId(0));
        let mut fill: Vec<u32> = self.start[..n].to_vec();
        last.fill(u32::MAX);
        for id in body.block_ids() {
            distinct(&mut last, id, &mut |succ| {
                self.preds[fill[succ.index()] as usize] = id;
                fill[succ.index()] += 1;
            });
        }
    }

    pub(crate) fn of(&self, block: BlockId) -> &[BlockId] {
        &self.preds[self.start[block.index()] as usize..self.start[block.index() + 1] as usize]
    }
}

/// For each value, the block parameters it is passed to over edges, as ranges of one
/// array: what flows into parameters, read forward.
pub(crate) struct PassedTo {
    start: Vec<u32>,
    params: Vec<ValueId>,
}

/// For each block parameter, the arguments passed to it over edges, as ranges of one
/// array: what flows into parameters, read backward.
pub(crate) struct Incoming {
    start: Vec<u32>,
    args: Vec<ValueId>,
}

/// Calls `f` with every argument of every edge and the parameter it is passed to.
fn each_pass(body: &Body, mut f: impl FnMut(ValueId, ValueId)) {
    for block in &body.blocks {
        for (edge, kind) in block.term.edges() {
            let offset = usize::from(kind == EdgeKind::Unwind);
            let params = body.params_of(edge.block);
            for (i, &arg) in body.list(edge.args).iter().enumerate() {
                f(arg, params[i + offset]);
            }
        }
    }
}

/// One array of lists grouped by key, in the order the pairs come.
fn group(n: usize, pairs: impl Fn(&mut dyn FnMut(ValueId, ValueId))) -> (Vec<u32>, Vec<ValueId>) {
    let mut start = vec![0u32; n + 1];
    pairs(&mut |key, _| start[key.index() + 1] += 1);
    for i in 0..n {
        start[i + 1] += start[i];
    }
    let mut items = vec![ValueId(0); start[n] as usize];
    let mut fill = start.clone();
    pairs(&mut |key, item| {
        items[fill[key.index()] as usize] = item;
        fill[key.index()] += 1;
    });
    (start, items)
}

impl PassedTo {
    pub(crate) fn new(body: &Body) -> Self {
        let (start, params) = group(body.values.len(), |f| each_pass(body, f));
        Self { start, params }
    }

    pub(crate) fn of(&self, value: ValueId) -> &[ValueId] {
        &self.params[self.start[value.index()] as usize..self.start[value.index() + 1] as usize]
    }
}

impl Incoming {
    pub(crate) fn new(body: &Body) -> Self {
        let (start, args) = group(body.values.len(), |f| each_pass(body, |arg, param| f(param, arg)));
        Self { start, args }
    }

    pub(crate) fn of(&self, param: ValueId) -> &[ValueId] {
        &self.args[self.start[param.index()] as usize..self.start[param.index() + 1] as usize]
    }
}

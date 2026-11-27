//! Definite assignment: reads that may see a variable before any assignment.
//!
//! In SSA form a read before assignment is a use of the undefined constant, directly or
//! through block parameters. The analysis marks every value that may be undefined and
//! lists the reads of such values.

use tx0_ir::{BlockId, Body, Constant, EdgeKind, Inst, ValueId};

/// A read of a value that may be undefined.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct UndefinedRead {
    pub block: BlockId,
    /// The instruction that reads, or `None` for the terminator.
    pub inst: Option<usize>,
    pub value: ValueId,
}

/// Whether each value may be undefined: the undefined constant, and parameters that
/// receive a value that may be undefined over some edge.
#[must_use]
pub fn maybe_undefined(body: &Body) -> Vec<bool> {
    let mut undefined = vec![false; body.values.len()];
    // For each value, the parameters it is passed to.
    let mut passed_to: Vec<Vec<ValueId>> = vec![Vec::new(); body.values.len()];
    let mut pending = Vec::new();
    for block in &body.blocks {
        for inst in &block.insts {
            if let Inst::Const { dst, value: Constant::Undef } = inst {
                undefined[dst.index()] = true;
                pending.push(*dst);
            }
        }
        for (edge, kind) in block.term.edges() {
            let offset = usize::from(kind == EdgeKind::Unwind);
            let params = &body.block(edge.block).params;
            for (i, &arg) in edge.args.iter().enumerate() {
                passed_to[arg.index()].push(params[i + offset]);
            }
        }
    }
    while let Some(v) = pending.pop() {
        for param in std::mem::take(&mut passed_to[v.index()]) {
            if !undefined[param.index()] {
                undefined[param.index()] = true;
                pending.push(param);
            }
        }
    }
    undefined
}

/// The reads by instructions and terminators of values that may be undefined. Passing
/// such a value on to a block parameter is not a read.
#[must_use]
pub fn undefined_reads(body: &Body) -> Vec<UndefinedRead> {
    let undefined = maybe_undefined(body);
    let mut reads = Vec::new();
    for id in body.block_ids() {
        let block = body.block(id);
        for (i, inst) in block.insts.iter().enumerate() {
            inst.uses(|value| {
                if undefined[value.index()] {
                    reads.push(UndefinedRead { block: id, inst: Some(i), value });
                }
            });
        }
        block.term.uses(|value| {
            if undefined[value.index()] {
                reads.push(UndefinedRead { block: id, inst: None, value });
            }
        });
    }
    reads
}

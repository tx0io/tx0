//! Definite assignment: reads that may see a variable before any assignment.
//!
//! In SSA form a read before assignment is a use of the undefined constant, directly or
//! through block parameters. The analysis marks every value that may be undefined and
//! lists the reads of such values.

use tx0_ir::{BlockId, Body, Constant, Inst, ValueId};

use crate::graph::PassedTo;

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
    let mut pending = Vec::new();
    for inst in &body.insts {
        if let Inst::Const { dst, value: Constant::Undef } = inst {
            undefined[dst.index()] = true;
            pending.push(*dst);
        }
    }
    if pending.is_empty() {
        return undefined;
    }
    let passed_to = PassedTo::new(body);
    while let Some(v) = pending.pop() {
        for &param in passed_to.of(v) {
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
        for (i, inst) in body.insts_of(id).iter().enumerate() {
            body.uses(inst, |value| {
                if undefined[value.index()] {
                    reads.push(UndefinedRead { block: id, inst: Some(i), value });
                }
            });
        }
        body.term_uses(&block.term, |value| {
            if undefined[value.index()] {
                reads.push(UndefinedRead { block: id, inst: None, value });
            }
        });
    }
    reads
}

//! Checking the invariants of a body.

use std::fmt;

use crate::body::{BlockId, Body, Def, EdgeKind, Terminator, ValueId};
use crate::dom::Dominators;

/// A broken invariant, with where it was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyError {
    pub block: BlockId,
    pub message: String,
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.block, self.message)
    }
}

impl std::error::Error for VerifyError {}

/// Checks that
///
/// - every block is reachable from the entry, and the entry is no jump target,
/// - every value is defined exactly once, and the recorded definition sites agree,
/// - every use is dominated by its definition: within a block, definitions come before
///   uses; edge arguments are uses at the end of the jumping block; call results are
///   defined at the start of the normal successor, which has no other incoming edge,
/// - every edge passes as many arguments as its target has parameters, one fewer for
///   the exceptional edges of calls, which pass the thrown value implicitly.
///
/// # Errors
///
/// The first broken invariant found, in block order.
pub fn verify(body: &Body) -> Result<(), VerifyError> {
    let fail = |block: BlockId, message: String| Err(error(block, message));
    if body.blocks.is_empty() {
        return fail(BlockId::ENTRY, "the body has no blocks".to_owned());
    }
    let doms = Dominators::new(body);
    let preds = body.predecessors();
    if !preds[0].is_empty() {
        return fail(BlockId::ENTRY, "the entry block is a jump target".to_owned());
    }
    let defs = definitions(body, &doms, &preds)?;
    // A use at `(block, position)` is fine if the definition dominates it. Position
    // `usize::MAX` stands for the end of the block.
    let available = |value: ValueId, block: BlockId, position: usize| -> bool {
        let Some(Some(def)) = defs.get(value.index()) else { return false };
        match *def {
            Def::Param { block: b, .. } => doms.dominates(b, block),
            Def::Inst { block: b, index, .. } => {
                if b == block {
                    (index as usize) < position
                } else {
                    doms.dominates(b, block)
                }
            }
            Def::CallResult { block: b, .. } => {
                let Terminator::Call { normal, .. } = &body.block(b).term else { return false };
                doms.dominates(normal.block, block)
            }
        }
    };
    for id in body.block_ids() {
        let block = body.block(id);
        for (index, inst) in body.insts_of(id).iter().enumerate() {
            let mut bad = None;
            body.uses(inst, |v| {
                if bad.is_none() && !available(v, id, index) {
                    bad = Some(v);
                }
            });
            if let Some(v) = bad {
                return fail(
                    id,
                    format!("{v} is used by instruction {index} where its definition does not dominate"),
                );
            }
        }
        let mut bad = None;
        body.term_uses(&block.term, |v| {
            if bad.is_none() && !available(v, id, usize::MAX) {
                bad = Some(v);
            }
        });
        if let Some(v) = bad {
            return fail(id, format!("{v} is used by the terminator where its definition does not dominate"));
        }
        for (edge, kind) in block.term.edges() {
            let Some(target) = body.blocks.get(edge.block.index()) else {
                return fail(id, format!("jump to {} which does not exist", edge.block));
            };
            let expected = match kind {
                EdgeKind::Normal => Some(target.params.len()),
                EdgeKind::Unwind => target.params.len().checked_sub(1),
            };
            if expected != Some(edge.args.len()) {
                return fail(
                    id,
                    format!(
                        "the edge to {} passes {} arguments for {} parameters",
                        edge.block,
                        edge.args.len(),
                        target.params.len()
                    ),
                );
            }
            if let Some(&v) = body.list(edge.args).iter().find(|&&v| !available(v, id, usize::MAX)) {
                return fail(
                    id,
                    format!("{v} is passed to {} where its definition does not dominate", edge.block),
                );
            }
        }
    }
    Ok(())
}

fn error(block: BlockId, message: String) -> VerifyError {
    VerifyError { block, message }
}

/// Where each value is defined, found by scanning, checked against the recorded sites.
fn definitions(
    body: &Body,
    doms: &Dominators,
    preds: &[Vec<BlockId>],
) -> Result<Vec<Option<Def>>, VerifyError> {
    let mut defs: Vec<Option<Def>> = vec![None; body.values.len()];
    let mut define = |value: ValueId, def: Def, block: BlockId| -> Result<(), VerifyError> {
        let Some(slot) = defs.get_mut(value.index()) else {
            return Err(error(block, format!("{value} is out of range")));
        };
        if slot.is_some() {
            return Err(error(block, format!("{value} is defined twice")));
        }
        if body.values[value.index()].def != def {
            return Err(error(block, format!("{value} is recorded as defined elsewhere")));
        }
        *slot = Some(def);
        Ok(())
    };
    let at = |index: usize| u32::try_from(index).unwrap_or(u32::MAX);
    for id in body.block_ids() {
        let block = body.block(id);
        if !doms.is_reachable(id) {
            return Err(error(id, "the block is unreachable".to_owned()));
        }
        if body.spans.len() != body.insts.len() || block.range().end > body.insts.len() {
            return Err(error(id, "the block has not one span per instruction".to_owned()));
        }
        for (index, &param) in body.params_of(id).iter().enumerate() {
            define(param, Def::Param { block: id, index: at(index) }, id)?;
        }
        for (index, inst) in body.insts_of(id).iter().enumerate() {
            for (result, &dst) in body.defs(inst).iter().enumerate() {
                define(dst, Def::Inst { block: id, index: at(index), result: at(result) }, id)?;
            }
        }
        if let Terminator::Call { call, normal, .. } = &block.term {
            for (index, &dst) in body.list(call.dsts).iter().enumerate() {
                define(dst, Def::CallResult { block: id, index: at(index) }, id)?;
            }
            if preds[normal.block.index()].len() != 1 {
                let message =
                    format!("the normal successor {} of a call has other predecessors", normal.block);
                return Err(error(id, message));
            }
        }
    }
    if let Some(index) = defs.iter().position(Option::is_none) {
        return Err(error(BlockId::ENTRY, format!("v{index} is never defined")));
    }
    Ok(defs)
}

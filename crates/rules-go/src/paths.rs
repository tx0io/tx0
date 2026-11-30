//! Paths through a lowered body on which something acquired is not released: a file not
//! closed, a lock not unlocked, a context not cancelled.
//!
//! The search starts right after the acquisition and follows the normal edges of the
//! control flow graph; panics are not followed. A path ends where the resource is
//! released or handed elsewhere, which the caller decides instruction by instruction, and
//! where a branch shows that the acquisition failed, such as the `err != nil` branch after
//! `f, err := os.Open(path)`. A `return` reached on a path that has not ended is reported.
//!
//! `defer` statements are lowered where they are written, as an intrinsic `go.defer`
//! whose first argument is the deferred function; a deferred method is a value made by an
//! intrinsic `go.method.<Name>` from its receiver. A deferred release therefore ends every
//! path that passes the `defer` statement, which is when it takes effect.

use tx0_ir::{
    BlockId, Body, Call, Callee, Constant, Edge, Inst, OpKind, Place, Pooled, Span, Terminator, ValueId,
};

/// What an instruction or a call does to the resource being followed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Nothing that matters.
    Keeps,
    /// It releases the resource, or hands it to code that may: the path ends.
    Ends,
}

/// The spans of the `return` statements that can be reached from just after the
/// instruction `start` of `block` without passing an instruction or call for which
/// `effect` says [`Effect::Ends`], and without taking a branch on a condition for which
/// `failed` says the acquisition failed on that side. `failed(cond)` gives `Some(true)`
/// when the acquisition failed if `cond` holds, `Some(false)` when it failed if `cond`
/// does not hold. A value of `tracked` passed along an edge ends the path too, since it
/// then lives on under another name.
pub(crate) fn open_returns(
    body: &Body,
    block: BlockId,
    start: usize,
    tracked: &[ValueId],
    effect: &dyn Fn(&Inst<Pooled>) -> Effect,
    failed: &dyn Fn(ValueId) -> Option<bool>,
) -> Vec<Span> {
    let mut seen = vec![false; body.blocks.len()];
    seen[block.index()] = true;
    let mut found = Vec::new();
    // Blocks to visit, from which instruction, and the span of the jump that led there.
    let mut stack = vec![(block, start, body.block(block).span)];
    while let Some((id, from, jumped)) = stack.pop() {
        let current = body.block(id);
        if body.insts_of(id).iter().skip(from).any(|inst| effect(inst) == Effect::Ends) {
            continue;
        }
        let at = if current.term_span == body.span || current.term_span == Span::default() {
            jumped
        } else {
            current.term_span
        };
        let mut next = |edge: &Edge<Pooled>| {
            if body.list(edge.args).iter().any(|a| tracked.contains(a)) {
                return;
            }
            let target = edge.block.index();
            if !seen[target] {
                seen[target] = true;
                stack.push((edge.block, 0, at));
            }
        };
        match &current.term {
            Terminator::Return(values) => {
                if !body.list(*values).iter().any(|v| tracked.contains(v)) {
                    found.push(at);
                }
            }
            Terminator::Goto(edge) => next(edge),
            Terminator::Branch { cond, then, else_ } => match failed(*cond) {
                Some(true) => next(else_),
                Some(false) => next(then),
                None => {
                    next(then);
                    next(else_);
                }
            },
            Terminator::Switch { arms, default, .. } => {
                for (_, edge) in arms {
                    next(edge);
                }
                next(default);
            }
            Terminator::Call { call, normal, .. } => {
                if effect(&Inst::Call(call.clone())) == Effect::Keeps {
                    next(normal);
                }
            }
            Terminator::Throw(_) | Terminator::Unreachable => {}
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Whether a value is nil. In a file with an import whose name is not known from its path,
/// such as `k8s.io/klog/v2`, that import could provide a `nil` of its own, so the lowering
/// reads the name as a package variable; it is taken to be the predeclared one here.
pub(crate) fn is_null(body: &Body, value: ValueId) -> bool {
    match body.def_inst(value) {
        Some(Inst::Const { value: Constant::Null, .. }) => true,
        Some(Inst::Load { place, .. }) => match body.place(*place) {
            Place::Global(sym) => body.symbol(*sym).rsplit('.').next() == Some("nil"),
            _ => false,
        },
        _ => false,
    }
}

/// The values a body stores in cells, by cell, made once per body: the conditions of every
/// branch on every path from every acquisition look them up.
pub(crate) struct CellStores(std::collections::HashSet<(ValueId, ValueId)>);

impl CellStores {
    pub(crate) fn of(body: &Body) -> Self {
        let mut stores = std::collections::HashSet::new();
        for inst in &body.insts {
            if let Inst::Store { place, value } = inst
                && let Place::Cell(cell) = *body.place(*place)
            {
                stores.insert((cell, *value));
            }
        }
        Self(stores)
    }
}

/// For a branch condition, whether it tests `err != nil` (`Some(true)`) or `err == nil`
/// (`Some(false)`) for the given error value.
pub(crate) fn tests_error(body: &Body, stores: &CellStores, cond: ValueId, err: ValueId) -> Option<bool> {
    let Some(Inst::Op { op, args, .. }) = body.def_inst(cond) else { return None };
    let [a, b] = body.list(*args) else { return None };
    let is_err = |v: ValueId| v == err || stored_error(body, stores, v, err);
    let compares = (is_err(*a) && is_null(body, *b)) || (is_err(*b) && is_null(body, *a));
    match op {
        OpKind::Ne if compares => Some(true),
        OpKind::Eq if compares => Some(false),
        OpKind::Not => tests_error(body, stores, *a, err).map(|holds| !holds),
        _ => None,
    }
}

/// Whether a value is read from the cell that the error was stored in. An error variable
/// that a deferred function literal assigns, such as a named result, lives in a cell.
fn stored_error(body: &Body, stores: &CellStores, value: ValueId, err: ValueId) -> bool {
    let Some(Inst::Load { place, .. }) = body.def_inst(value) else { return false };
    let Place::Cell(cell) = *body.place(*place) else { return false };
    stores.0.contains(&(cell, err))
}

/// Where the results of the calls of a body are defined: the block and the index of the
/// first instruction after the call, with the call itself.
pub(crate) fn calls(body: &Body) -> Vec<(BlockId, usize, &Call<Pooled>)> {
    let mut out = Vec::new();
    for id in body.block_ids() {
        let block = body.block(id);
        for (i, inst) in body.insts_of(id).iter().enumerate() {
            if let Inst::Call(call) = inst {
                out.push((id, i + 1, call));
            }
        }
        if let Terminator::Call { call, normal, .. } = &block.term {
            out.push((normal.block, 0, call));
        }
    }
    out
}

/// Whether a call goes to the function of an imported package with the given path, as
/// `os.Open`.
pub(crate) fn calls_static(body: &Body, call: &Call<Pooled>, functions: &[&str]) -> bool {
    matches!(call.callee, Callee::Static(sym) if functions.contains(&body.symbol(sym)))
}

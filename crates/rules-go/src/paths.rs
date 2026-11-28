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

use tx0_ir::{BlockId, Body, Callee, Constant, Edge, Inst, OpKind, Span, Terminator, ValueId};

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
    effect: &dyn Fn(&Inst) -> Effect,
    failed: &dyn Fn(ValueId) -> Option<bool>,
) -> Vec<Span> {
    let mut seen = vec![false; body.blocks.len()];
    seen[block.index()] = true;
    let mut found = Vec::new();
    // Blocks to visit, from which instruction, and the span of the jump that led there.
    let mut stack = vec![(block, start, body.block(block).span)];
    while let Some((id, from, jumped)) = stack.pop() {
        let current = body.block(id);
        if current.insts.iter().skip(from).any(|inst| effect(inst) == Effect::Ends) {
            continue;
        }
        let at = if current.term_span == body.span || current.term_span == Span::default() {
            jumped
        } else {
            current.term_span
        };
        let mut next = |edge: &Edge| {
            if edge.args.iter().any(|a| tracked.contains(a)) {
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
                if !values.iter().any(|v| tracked.contains(v)) {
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
        Some(Inst::Load { place: tx0_ir::Place::Global(sym), .. }) => {
            body.symbol(*sym).rsplit('.').next() == Some("nil")
        }
        _ => false,
    }
}

/// For a branch condition, whether it tests `err != nil` (`Some(true)`) or `err == nil`
/// (`Some(false)`) for the given error value.
pub(crate) fn tests_error(body: &Body, cond: ValueId, err: ValueId) -> Option<bool> {
    let Some(Inst::Op { op, args, .. }) = body.def_inst(cond) else { return None };
    let [a, b] = args.as_slice() else { return None };
    let is_err = |v: ValueId| v == err || stored_error(body, v, err);
    let compares = (is_err(*a) && is_null(body, *b)) || (is_err(*b) && is_null(body, *a));
    match op {
        OpKind::Ne if compares => Some(true),
        OpKind::Eq if compares => Some(false),
        OpKind::Not => tests_error(body, *a, err).map(|holds| !holds),
        _ => None,
    }
}

/// Whether a value is read from the cell that the error was stored in. An error variable
/// that a deferred function literal assigns, such as a named result, lives in a cell.
fn stored_error(body: &Body, value: ValueId, err: ValueId) -> bool {
    let Some(Inst::Load { place: tx0_ir::Place::Cell(cell), .. }) = body.def_inst(value) else {
        return false;
    };
    body.blocks.iter().flat_map(|b| &b.insts).any(|inst| {
        matches!(inst, Inst::Store { place: tx0_ir::Place::Cell(c), value } if c == cell && *value == err)
    })
}

/// Where the results of the calls of a body are defined: the block and the index of the
/// first instruction after the call, with the call itself.
pub(crate) fn calls(body: &Body) -> Vec<(BlockId, usize, &tx0_ir::Call)> {
    let mut out = Vec::new();
    for id in body.block_ids() {
        let block = body.block(id);
        for (i, inst) in block.insts.iter().enumerate() {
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
pub(crate) fn calls_static(body: &Body, call: &tx0_ir::Call, functions: &[&str]) -> bool {
    matches!(call.callee, Callee::Static(sym) if functions.contains(&body.symbol(sym)))
}

/// What an instruction does with a value that a rule follows into the functions of the
/// file, as the rule judges it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Use {
    /// Nothing that matters.
    None,
    /// It releases the resource.
    Releases,
    /// It hands the value to code whose effect is not known.
    Escapes,
    /// It passes the value to the function of this file with the given key, as its
    /// entry parameter with the given index, which for a method counts the receiver.
    Passes(String, usize),
}

/// What a function of the file does with one of its parameters, over all its paths.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Handling {
    /// It neither releases the parameter nor hands it on, so the caller still holds it.
    Keeps,
    /// It releases the parameter on every path to a `return`.
    Releases,
    /// Anything else: the parameter may be released on some paths only, or handed on.
    Unknown,
}

/// How many calls deep a summary follows a value through the functions of the file.
const SUMMARY_DEPTH: u8 = 3;

/// How a rule judges one instruction of a body for the value it follows.
pub(crate) type Judge<'j> = dyn Fn(&Body, &Inst, ValueId) -> Use + 'j;

/// What the function of this file with the key `callee` (`pkg.f` or `pkg.T.m`) does with
/// its entry parameter `param`, as `judge` sees each of its instructions. A function that
/// is not in the file, has constructs the lowering does not understand, or takes the
/// parameter as variadic, is [`Handling::Unknown`]; so is a parameter that the function
/// returns or passes along an edge, since it then lives on under another name.
pub(crate) fn handling(
    lowered: &crate::lower::Lowered,
    callee: &str,
    param: usize,
    judge: &Judge<'_>,
) -> Handling {
    handling_at(lowered, callee, param, judge, SUMMARY_DEPTH)
}

fn handling_at(
    lowered: &crate::lower::Lowered,
    callee: &str,
    param: usize,
    judge: &Judge<'_>,
    depth: u8,
) -> Handling {
    if depth == 0 {
        return Handling::Unknown;
    }
    let Some(body) = lowered.bodies.iter().map(|b| &b.body).find(|b| key_is(b, callee)) else {
        return Handling::Unknown;
    };
    if body.flags.contains(tx0_ir::BodyFlags::OPAQUE)
        || body.params.get(param).is_none_or(|p| p.kind == tx0_ir::ParamKind::Rest)
    {
        return Handling::Unknown;
    }
    let Some(&value) = body.blocks.first().and_then(|entry| entry.params.get(param)) else {
        return Handling::Unknown;
    };
    let effect = |inst: &Inst| match judge(body, inst, value) {
        Use::Passes(next, at) => match handling_at(lowered, &next, at, judge, depth - 1) {
            Handling::Keeps => Use::None,
            Handling::Releases => Use::Releases,
            Handling::Unknown => Use::Escapes,
        },
        other => other,
    };
    let mut releases = false;
    for block in &body.blocks {
        let term_call = match &block.term {
            Terminator::Call { call, .. } => Some(Inst::Call(call.clone())),
            _ => None,
        };
        for inst in block.insts.iter().chain(term_call.as_ref()) {
            match effect(inst) {
                Use::Escapes | Use::Passes(..) => return Handling::Unknown,
                Use::Releases => releases = true,
                Use::None => {}
            }
        }
        let returned = matches!(&block.term, Terminator::Return(values) if values.contains(&value));
        if returned || block.term.edges().any(|(edge, _)| edge.args.contains(&value)) {
            return Handling::Unknown;
        }
    }
    if !releases {
        return Handling::Keeps;
    }
    let ends = |inst: &Inst| if effect(inst) == Use::Releases { Effect::Ends } else { Effect::Keeps };
    let never = |_: ValueId| None;
    if open_returns(body, BlockId(0), 0, &[], &ends, &never).is_empty() {
        Handling::Releases
    } else {
        Handling::Unknown
    }
}

/// What an instruction does to a path that follows `value`, as `judge` sees it: a call of
/// a function of this file that keeps the value lets the path go on, any other use but
/// [`Use::None`] ends it.
pub(crate) fn effect_of(
    file: &crate::lower::Lowered,
    body: &Body,
    inst: &Inst,
    value: ValueId,
    judge: &Judge<'_>,
) -> Effect {
    match judge(body, inst, value) {
        Use::None => Effect::Keeps,
        Use::Passes(callee, at) if handling(file, &callee, at, judge) == Handling::Keeps => Effect::Keeps,
        _ => Effect::Ends,
    }
}

/// Whether the body releases `value` somewhere, itself or through a function of this file
/// that releases it on every path.
pub(crate) fn released_somewhere(
    file: &crate::lower::Lowered,
    body: &Body,
    value: ValueId,
    judge: &Judge<'_>,
) -> bool {
    let releases = |inst: &Inst| match judge(body, inst, value) {
        Use::Releases => true,
        Use::Passes(callee, at) => handling(file, &callee, at, judge) == Handling::Releases,
        Use::None | Use::Escapes => false,
    };
    body.blocks.iter().any(|b| {
        b.insts.iter().any(releases)
            || matches!(&b.term, Terminator::Call { call, .. } if releases(&Inst::Call(call.clone())))
    })
}

/// Whether a body is the function or method with the key `pkg.f` or `pkg.T.m`.
fn key_is(body: &Body, key: &str) -> bool {
    let (package, path) = (&*body.func.package, &*body.func.path);
    body.kind != tx0_ir::BodyKind::Closure
        && key.len() == package.len() + 1 + path.len()
        && key.starts_with(package)
        && key.ends_with(path)
        && key.as_bytes()[package.len()] == b'.'
}

/// The function of this file that a call passes `value` to, with the index of the entry
/// parameter that receives it: a call of a function of the package, or a method call on
/// the receiver of the method `body`, which goes to a method of the same type when the
/// file declares one of that name.
pub(crate) fn passed(body: &Body, call: &tx0_ir::Call, value: ValueId) -> Option<(String, usize)> {
    match call.callee {
        Callee::Static(sym) => {
            let at = call.args.iter().position(|&a| a == value)?;
            let key = body.symbol(sym);
            // Functions of imported packages carry their import path instead.
            let local = key.strip_prefix(&*body.func.package)?.strip_prefix('.')?;
            (!local.contains(['.', '/'])).then(|| (key.to_owned(), at))
        }
        Callee::Virtual { receiver, selector } if body.kind == tx0_ir::BodyKind::Method => {
            let own = *body.blocks.first()?.params.first()?;
            if receiver != own {
                return None;
            }
            let ty = body.func.path.split('.').next()?;
            let at = match call.args.iter().position(|&a| a == value) {
                Some(i) => i + 1,
                None if receiver == value => 0,
                None => return None,
            };
            Some((format!("{}.{ty}.{}", body.func.package, body.symbol(selector)), at))
        }
        _ => None,
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, BodyFlags, Callee, Inst, Place, Pooled, Sym, ValueId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::Lowering;
use crate::paths::{Effect, calls, open_returns};

/// ```go
/// s.mu.Lock()
/// if s.closed {
///     return errClosed // s.mu stays locked
/// }
/// s.mu.Unlock()
/// ```
/// The function unlocks the mutex on its main path, but returns on another path while it
/// still holds it. The next goroutine that locks the mutex then waits forever. Deferring
/// the unlock right after the lock covers every path.
///
/// The rule follows each function through the shared IR from a call of `Lock` or `RLock`
/// to every `return`. The mutex is a variable or a field of a variable, as in `mu.Lock()`
/// or `s.mu.Lock()`. A path ends at a call of the matching `Unlock` or `RUnlock` on the
/// same mutex, a `defer` of one, a call of a method of the variable the mutex is a field
/// of, which may unlock it, or a call that passes the mutex, or that variable, to a
/// function. Only functions that unlock the mutex somewhere are checked,
/// since a function that only locks usually hands the lock to its caller on purpose. Left
/// alone are functions that defer the unlock somewhere, and functions that unlock the
/// mutex before they first lock it, which borrow a lock their caller holds and take it
/// back, locks taken inside an `if`, whose unlock is usually guarded by the same
/// condition, functions that hand the mutex to a function literal they return, and
/// functions with a function literal that unlocks the mutex or with the unlock as a method
/// value, as `release := lock.RUnlock`.
/// Functions with constructs the lowering does not understand are skipped.
pub(crate) struct LockHeldOnReturn(RuleInfo);

impl LockHeldOnReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-held-on-return",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a mutex that the function unlocks elsewhere is still locked on a path to a `return`",
        ))
    }
}

impl Default for LockHeldOnReturn {
    fn default() -> Self {
        Self::new()
    }
}

/// Which mutex a receiver names: a value, or a field of a value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mutex {
    Value(ValueId),
    Field(ValueId, Sym),
}

fn mutex(body: &Body, receiver: ValueId) -> Mutex {
    match body.def_inst(receiver) {
        Some(Inst::Load { place, .. }) => match *body.place(*place) {
            Place::Field { base, field } => Mutex::Field(base, field),
            _ => Mutex::Value(receiver),
        },
        _ => Mutex::Value(receiver),
    }
}

impl Rule for LockHeldOnReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lowered = Lowering::all(cx);
        let mut found: Vec<(tx0_ir::Span, String)> = Vec::new();
        for lowered in lowered.iter().flat_map(|f| f.iter()) {
            let body = &lowered.body;
            if body.flags.contains(BodyFlags::OPAQUE) {
                continue;
            }
            for (block, start, call) in calls(body) {
                let Callee::Virtual { receiver, selector } = call.callee else { continue };
                let unlock = match body.symbol(selector) {
                    "Lock" => "Unlock",
                    "RLock" => "RUnlock",
                    _ => continue,
                };
                if !call.args.is_empty() {
                    continue;
                }
                let held = mutex(body, receiver);
                let base = match held {
                    Mutex::Value(v) | Mutex::Field(v, _) => v,
                };
                let releases = |inst: &Inst<Pooled>| releases(body, inst, held, unlock);
                let unlocked_somewhere = body.insts.iter().any(releases)
                    || body.blocks.iter().any(|b| {
                        matches!(&b.term, tx0_ir::Terminator::Call { call, .. } if releases(&Inst::Call(call.clone())))
                    });
                if !unlocked_somewhere || borrowed(body, held, unlock) {
                    continue;
                }
                let effect = |inst: &Inst<Pooled>| {
                    let passes = matches!(inst, Inst::Call(c) if body.list(c.args).contains(&base) || body.list(c.args).contains(&receiver)
                            || matches!(c.callee, Callee::Virtual { receiver: r, .. } if r == base))
                        || matches!(inst, Inst::MakeClosure { captures, .. } if body.list(*captures).contains(&base));
                    if releases(inst) || passes { Effect::Ends } else { Effect::Keeps }
                };
                let never = |_: ValueId| None;
                let span = body.value(receiver).span;
                let shown = crate::syntax::covering_range(cx.tree().root(), span.start, span.end);
                let name = cx.text_of(shown).to_owned();
                if name.contains(char::is_whitespace)
                    || defers_unlock(cx.tree().node(lowered.node), &name, unlock)
                    || unlocks_elsewhere(cx.tree().node(lowered.node), unlock)
                    || conditional(shown)
                {
                    continue;
                }
                for at in open_returns(body, block, start, &[], &effect, &never) {
                    found.push((at, name.clone()));
                }
            }
        }
        found.sort();
        found.dedup();
        let root = cx.tree().root();
        for (at, name) in found {
            let symbol = crate::symbol(crate::syntax::covering_offset(root, at.start));
            cx.report_span(
                Span::new(at.start, at.end),
                symbol,
                format!("`{name}` is still locked when the function returns here"),
            )
            .note("unlock it on this path too, or defer the unlock right after the lock")
            .emit();
        }
    }
}

/// Whether the function defers the unlock, which covers the paths after any lock, or
/// releases the mutex before it first locks it, so that the caller holds the lock and the
/// function only lets go of it for a while.
fn borrowed(body: &Body, held: Mutex, unlock: &str) -> bool {
    let mut first: Option<(u32, bool)> = None;
    for id in body.block_ids() {
        let block = body.block(id);
        let calls = body.insts_of(id).iter().zip(body.spans_of(id)).map(|(inst, span)| (inst.clone(), *span));
        let term = match &block.term {
            tx0_ir::Terminator::Call { call, .. } => Some((Inst::Call(call.clone()), block.term_span)),
            _ => None,
        };
        for (inst, span) in calls.chain(term) {
            if let Inst::Intrinsic { name, args, .. } = &inst
                && body.symbol(*name).strip_prefix("go.method.") == Some(unlock)
                && body.list(*args).first().is_some_and(|r| mutex(body, *r) == held)
            {
                return true;
            }
            let Inst::Call(call) = &inst else { continue };
            let Callee::Virtual { receiver, selector } = call.callee else { continue };
            let name = body.symbol(selector);
            let lock = if unlock == "Unlock" { "Lock" } else { "RLock" };
            if mutex(body, receiver) != held || (name != unlock && name != lock) {
                continue;
            }
            let releases = name == unlock;
            if first.is_none_or(|(at, _)| span.start < at) {
                first = Some((span.start, releases));
            }
        }
    }
    first.is_some_and(|(_, releases)| releases)
}

/// Whether the lock is taken in a branch of an `if`, as in `if shared { mu.Lock() }`,
/// whose unlock is usually guarded by the same condition, which the paths do not track.
fn conditional(receiver: tx0_syntax::SyntaxNode<'_>) -> bool {
    receiver
        .ancestors()
        .find(|a| a.kind() == tx0_go::kind::EXPR_STMT)
        .and_then(tx0_syntax::SyntaxNode::parent)
        .filter(|block| block.kind() == tx0_go::kind::BLOCK)
        .and_then(tx0_syntax::SyntaxNode::parent)
        .is_some_and(|p| p.kind() == tx0_go::kind::IF_STMT)
}

/// Whether the function defers a function literal that unlocks the mutex written as
/// `name`, which the IR shows only as a closure.
fn defers_unlock(function: tx0_syntax::SyntaxNode<'_>, name: &str, unlock: &str) -> bool {
    function.descendants().filter(|n| n.kind() == tx0_go::kind::DEFER_STMT).any(|stmt| {
        stmt.descendants().any(|call| {
            matches!(crate::syntax::method_call(call), Some((receiver, method))
                if method == unlock.as_bytes() && receiver.text() == name.as_bytes())
        })
    })
}

/// Whether the function lets something else unlock a mutex: a function literal that calls
/// the unlock, as `exit := func() { mu.Unlock() }`, or the unlock as a method value, as
/// `release := lock.RUnlock`, which the paths do not follow into their calls. The mutex is
/// often held in a variable there, which the IR shows only as the call that made it, so
/// any such unlock counts.
fn unlocks_elsewhere(function: tx0_syntax::SyntaxNode<'_>, unlock: &str) -> bool {
    let unlocks = |node: tx0_syntax::SyntaxNode<'_>| matches!(crate::syntax::method_call(node), Some((_, method)) if method == unlock.as_bytes());
    function.descendants().any(|n| {
        (n.kind() == tx0_go::kind::FUNC_LIT && n.descendants().any(unlocks))
            || (n.kind() == tx0_go::kind::SELECTOR_EXPR
                && n.child_token(tx0_go::kind::IDENT).is_some_and(|f| f.text() == unlock.as_bytes())
                && n.parent()
                    .is_none_or(|p| p.kind() != tx0_go::kind::CALL_EXPR || p.first_child() != Some(n)))
    })
}

/// Whether an instruction unlocks the mutex, or defers that.
fn releases(body: &Body, inst: &Inst<Pooled>, held: Mutex, unlock: &str) -> bool {
    match inst {
        Inst::Call(call) => matches!(
            call.callee,
            Callee::Virtual { receiver, selector } if body.symbol(selector) == unlock && mutex(body, receiver) == held
        ),
        Inst::Intrinsic { name, args, .. } => {
            body.symbol(*name).strip_prefix("go.method.") == Some(unlock)
                && body.list(*args).first().is_some_and(|r| mutex(body, *r) == held)
        }
        _ => false,
    }
}

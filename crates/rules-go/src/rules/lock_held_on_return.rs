use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, BodyFlags, Callee, Inst, Place, Sym, ValueId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::Lowered;
use crate::paths::{Effect, Use, calls, effect_of, open_returns, passed, released_somewhere};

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
/// function. A method of the same type, or a function of the same file, that is given the
/// variable is looked into, a few calls deep: when it neither unlocks the mutex nor hands
/// the variable on, the path goes on past the call. Only functions that unlock the mutex somewhere are checked,
/// since a function that only locks usually hands the lock to its caller on purpose. Left
/// alone are functions that defer the unlock somewhere, and functions that unlock the
/// mutex before they first lock it, which borrow a lock their caller holds and take it
/// back, locks taken inside an `if`, whose unlock is usually guarded by the same
/// condition, and functions that hand the mutex to a function literal they return.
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
        Some(Inst::Load { place: Place::Field { base, field }, .. }) => Mutex::Field(*base, *field),
        _ => Mutex::Value(receiver),
    }
}

impl Rule for LockHeldOnReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let file = Lowered::of(cx);
        let mut found: Vec<(tx0_ir::Span, String)> = Vec::new();
        for lowered in &file.bodies {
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
                let releases = |inst: &Inst| releases(body, inst, held, unlock);
                let field = match held {
                    Mutex::Field(_, field) => Some(body.symbol(field)),
                    Mutex::Value(_) => None,
                };
                let judge = |other: &Body, inst: &Inst, value: ValueId| match field {
                    // Symbols are numbered per body, so the field is found again by name.
                    Some(name) => match other.find_symbol(name) {
                        Some(field) => judge(other, inst, Mutex::Field(value, field), unlock),
                        None => judge(other, inst, Mutex::Field(value, tx0_ir::Sym(u32::MAX)), unlock),
                    },
                    None => Use::Escapes,
                };
                let unlocked_somewhere = if field.is_some() {
                    released_somewhere(&file, body, base, &judge)
                } else {
                    body.blocks.iter().any(|b| {
                        b.insts.iter().any(releases)
                            || matches!(&b.term, tx0_ir::Terminator::Call { call, .. } if releases(&Inst::Call(call.clone())))
                    })
                };
                if !unlocked_somewhere || borrowed(body, held, unlock) {
                    continue;
                }
                let effect = |inst: &Inst| {
                    if field.is_some() {
                        return effect_of(&file, body, inst, base, &judge);
                    }
                    let passes = matches!(inst, Inst::Call(c) if c.args.contains(&base) || c.args.contains(&receiver)
                            || matches!(c.callee, Callee::Virtual { receiver: r, .. } if r == base))
                        || matches!(inst, Inst::MakeClosure { captures, .. } if captures.contains(&base));
                    if releases(inst) || passes { Effect::Ends } else { Effect::Keeps }
                };
                let never = |_: ValueId| None;
                let span = body.value(receiver).span;
                let shown = crate::syntax::covering_range(cx.tree().root(), span.start, span.end);
                let name = cx.text_of(shown).to_owned();
                if name.contains(char::is_whitespace)
                    || defers_unlock(cx.tree().node(lowered.node), &name, unlock)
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
    for block in &body.blocks {
        let calls = block.insts.iter().zip(&block.spans).map(|(inst, span)| (inst.clone(), *span));
        let term = match &block.term {
            tx0_ir::Terminator::Call { call, .. } => Some((Inst::Call(call.clone()), block.term_span)),
            _ => None,
        };
        for (inst, span) in calls.chain(term) {
            if let Inst::Intrinsic { name, args, .. } = &inst
                && body.symbol(*name).strip_prefix("go.method.") == Some(unlock)
                && args.first().is_some_and(|r| mutex(body, *r) == held)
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

/// Whether an instruction unlocks the mutex, or defers that.
fn releases(body: &Body, inst: &Inst, held: Mutex, unlock: &str) -> bool {
    match inst {
        Inst::Call(call) => matches!(
            call.callee,
            Callee::Virtual { receiver, selector } if body.symbol(selector) == unlock && mutex(body, receiver) == held
        ),
        Inst::Intrinsic { name, args, .. } => {
            body.symbol(*name).strip_prefix("go.method.") == Some(unlock)
                && args.first().is_some_and(|r| mutex(body, *r) == held)
        }
        _ => false,
    }
}

/// What an instruction of a function that is given the variable holding the mutex does
/// with it: unlocks the mutex, hands the variable or the mutex to code that may unlock it,
/// or passes the variable to a function of this file whose summary decides.
fn judge(body: &Body, inst: &Inst, held: Mutex, unlock: &str) -> Use {
    let Mutex::Field(base, _) = held else { return Use::Escapes };
    if releases(body, inst, held, unlock) {
        return Use::Releases;
    }
    let mutex_of = |v: &ValueId| mutex(body, *v) == held;
    let hands = match inst {
        Inst::Call(call) => {
            if let Some((callee, at)) = passed(body, call, base) {
                return Use::Passes(callee, at);
            }
            call.args.contains(&base)
                || call.args.iter().any(mutex_of)
                || matches!(call.callee, Callee::Virtual { receiver, .. } if receiver == base)
                || call.callee == Callee::Value(base)
        }
        Inst::Store { value, .. } => *value == base || mutex_of(value),
        Inst::MakeClosure { captures, .. } => captures.contains(&base),
        Inst::Intrinsic { name, args, .. } => {
            let deferred_method = body.symbol(*name).starts_with("go.method.");
            !deferred_method && args.iter().any(|a| *a == base || mutex_of(a))
        }
        Inst::Op { op: tx0_ir::OpKind::Convert(_) | tx0_ir::OpKind::Opaque(_), args, .. } => {
            args.iter().any(|a| *a == base || mutex_of(a))
        }
        _ => false,
    };
    if hands { Use::Escapes } else { Use::None }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{BodyFlags, Callee, Inst, ValueId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::Lowered;
use crate::paths::{Use, calls, calls_static, effect_of, open_returns, passed};

/// ```go
/// ctx, cancel := context.WithTimeout(ctx, time.Second)
/// if cached {
///     return value // cancel is never called
/// }
/// defer cancel()
/// ```
/// A derived context holds a timer and a place in its parent until its cancel function
/// runs. On a path that returns without calling it, both stay until the parent ends, which
/// for a long-lived parent is a leak that grows with every call. Deferring the cancel
/// right after the context is made covers every path.
///
/// The rule follows each function through the shared IR from a call of `WithCancel`,
/// `WithTimeout`, `WithDeadline` or their `Cause` forms of `context` to every `return`.
/// A path ends where the cancel function is called, deferred, returned, stored, passed to
/// a function or captured by a function literal. A function of the same file that is
/// given the cancel function is looked into, a few calls deep: when it neither calls it
/// nor hands it on, the path goes on past the call. Functions with constructs the lowering
/// does not understand are skipped. A cancel function dropped with `_` is the subject of
/// `lost-cancel`.
pub(crate) struct CancelNotCalledOnPath(RuleInfo);

impl CancelNotCalledOnPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "cancel-not-called-on-path",
            Tier::Default,
            Level::Warning,
            &["bug", "resources"],
            "the cancel function of a derived context is not called on a path to a `return`",
        ))
    }
}

impl Default for CancelNotCalledOnPath {
    fn default() -> Self {
        Self::new()
    }
}

const DERIVE: [&str; 6] = [
    "context.WithCancel",
    "context.WithTimeout",
    "context.WithDeadline",
    "context.WithCancelCause",
    "context.WithTimeoutCause",
    "context.WithDeadlineCause",
];

impl Rule for CancelNotCalledOnPath {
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
            let mut uses_of: Option<Vec<u32>> = None;
            for (block, start, call) in calls(body) {
                let [_, cancel] = call.dsts.as_slice() else { continue };
                if !calls_static(body, call, &DERIVE) {
                    continue;
                }
                let cancel = *cancel;
                // A cancel function assigned to `_` is never used, which `lost-cancel` reports.
                if uses_of.get_or_insert_with(|| body.use_counts())[cancel.index()] == 0 {
                    continue;
                }
                let effect = |inst: &Inst| effect_of(&file, body, inst, cancel, &judge);
                let never = |_: ValueId| None;
                let name = body
                    .value(cancel)
                    .name
                    .map_or_else(|| "cancel".to_owned(), |s| body.symbol(s).to_owned());
                for at in open_returns(body, block, start, &[cancel], &effect, &never) {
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
                format!("`{name}` is not called before the function returns here"),
            )
            .note("defer the cancel function right after the context is made")
            .emit();
        }
    }
}

/// What an instruction does with the cancel function: calls it, hands it to code that may
/// call it, or passes it to a function of this file whose summary decides.
fn judge(body: &tx0_ir::Body, inst: &Inst, cancel: ValueId) -> Use {
    let hands = match inst {
        Inst::Call(call) => {
            if call.callee == Callee::Value(cancel) {
                return Use::Releases;
            }
            if let Some((callee, at)) = passed(body, call, cancel) {
                return Use::Passes(callee, at);
            }
            call.args.contains(&cancel)
        }
        Inst::Intrinsic { name, args, .. }
            if body.symbol(*name) == "go.defer" && args.first() == Some(&cancel) =>
        {
            return Use::Releases;
        }
        Inst::Store { value, .. } => *value == cancel,
        Inst::MakeClosure { captures, .. } => captures.contains(&cancel),
        Inst::Intrinsic { args, .. }
        | Inst::Op { op: tx0_ir::OpKind::Convert(_) | tx0_ir::OpKind::Opaque(_), args, .. } => {
            args.contains(&cancel)
        }
        _ => false,
    };
    if hands { Use::Escapes } else { Use::None }
}

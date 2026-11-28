use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, BodyFlags, Callee, Inst, Pooled, ValueId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::Lowering;
use crate::paths::{Effect, calls, calls_static, open_returns};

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
/// a function or captured by a function literal. Functions with constructs the lowering
/// does not understand are skipped. A cancel function dropped with `_` is the subject of
/// `lost-cancel`.
pub(crate) struct CancelNotCalledOnPath(RuleInfo);

impl CancelNotCalledOnPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "cancel-not-called-on-path",
            Tier::Recommended,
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
        let lowered = Lowering::all(cx);
        let mut found: Vec<(tx0_ir::Span, String)> = Vec::new();
        for lowered in lowered.iter().flat_map(|f| f.iter()) {
            let body = &lowered.body;
            if body.flags.contains(BodyFlags::OPAQUE) {
                continue;
            }
            let mut uses_of: Option<Vec<u32>> = None;
            for (block, start, call) in calls(body) {
                let [_, cancel] = body.list(call.dsts) else { continue };
                if !calls_static(body, call, &DERIVE) {
                    continue;
                }
                let cancel = *cancel;
                // A cancel function assigned to `_` is never used, which `lost-cancel` reports.
                if uses_of.get_or_insert_with(|| body.use_counts())[cancel.index()] == 0 {
                    continue;
                }
                let effect =
                    |inst: &Inst<Pooled>| if uses(body, inst, cancel) { Effect::Ends } else { Effect::Keeps };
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

/// Whether an instruction calls the cancel function or hands it elsewhere.
fn uses(body: &Body, inst: &Inst<Pooled>, cancel: ValueId) -> bool {
    match inst {
        Inst::Call(call) => call.callee == Callee::Value(cancel) || body.list(call.args).contains(&cancel),
        Inst::Store { value, .. } => *value == cancel,
        Inst::MakeClosure { captures, .. } => body.list(*captures).contains(&cancel),
        Inst::Intrinsic { args, .. } | Inst::Op { args, .. } => body.list(*args).contains(&cancel),
        _ => false,
    }
}

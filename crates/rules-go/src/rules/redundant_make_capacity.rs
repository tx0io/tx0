use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{CALL_EXPR, CHAN_TYPE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, int_value, is_builtin_call, may_vary, same_tokens};

/// `make([]int, n, n)` or `make(chan int, 0)`: the capacity of a slice defaults to its
/// length and a channel is unbuffered by default, so these arguments repeat the default
/// and only make the reader check that they do.
///
/// Reported are calls of the builtin `make` whose capacity is the same expression,
/// without calls, as the length, and calls that make a channel with the literal size `0`.
/// The fix removes the argument, which keeps what the call does, so it is safe.
pub(crate) struct RedundantMakeCapacity(RuleInfo);

impl RedundantMakeCapacity {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-make-capacity",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`make` is given a capacity or buffer size that is the default anyway",
        ))
    }
}

impl Default for RedundantMakeCapacity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantMakeCapacity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !is_builtin_call(&scopes, call, "make") {
                continue;
            }
            let args = arguments(call);
            let (removed, previous, message) = match args.as_slice() {
                [ty, size] if ty.kind() == CHAN_TYPE && int_value(*size) == Some(0) => {
                    (*size, *ty, "a channel is unbuffered without a size of 0")
                }
                [_, length, capacity] if same_tokens(*length, *capacity) && !may_vary(*length) => {
                    (*capacity, *length, "the capacity is the length by default")
                }
                _ => continue,
            };
            let span = Span::new(previous.text_range().end, removed.text_range().end);
            cx.report(removed, message)
                .fix(
                    Applicability::Safe,
                    "remove the argument",
                    vec![Edit { span, replacement: String::new() }],
                )
                .emit();
        }
    }
}

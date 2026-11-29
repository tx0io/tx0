use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, RETURN_STMT};

use super::{info, shape};
use crate::syntax::{completes, constant, own_descendants};

/// A function whose returns all give the same value, such as `true`, makes callers test a
/// result that cannot vary. Either some branches were meant to return something else, or
/// the function needs no result.
///
/// Reported are functions with at least two `return` statements of their own that all
/// return the same literal, and that cannot end without returning.
pub(crate) struct EveryReturnSameLiteral(RuleInfo);

impl EveryReturnSameLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "every-return-same-literal",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "every `return` of a function returns the same literal, so the result says nothing",
        ))
    }
}

impl Default for EveryReturnSameLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EveryReturnSameLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for function in shape::functions(cx).collect::<Vec<_>>() {
            let Some(block) = function.child(BLOCK) else { continue };
            let returns: Vec<_> =
                own_descendants(block).into_iter().filter(|n| n.kind() == RETURN_STMT).collect();
            if returns.len() < 2 || completes(block) {
                continue;
            }
            // Read the values only as far as they agree.
            let mut values = returns.iter().map(|r| r.first_child().and_then(constant));
            let Some(Some(first)) = values.next() else { continue };
            if values.all(|v| v.as_ref() == Some(&first)) {
                let Some(head) = shape::head(function) else { continue };
                let message =
                    format!("{} returns the same value on every path", shape::function_label(function));
                cx.report_span(shape::span_of(head), crate::symbol(function), message).emit();
            }
        }
    }
}

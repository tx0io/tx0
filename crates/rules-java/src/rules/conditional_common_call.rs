use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::CONDITIONAL_EXPR;

use crate::syntax::{Call, same_tokens, unparen};

/// `ok ? log(a, x) : log(b, x)` repeats the call to vary one argument. `log(ok ? a : b, x)`
/// shows what actually depends on the condition.
///
/// Reported is a conditional expression whose branches are calls of the same method on the
/// same receiver with the same number of arguments, differing in exactly one.
pub(crate) struct ConditionalCommonCall(RuleInfo);

impl ConditionalCommonCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "conditional-common-call",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "both branches of a conditional expression call the same method with arguments that differ in one place, where the choice could go inside the call",
        ))
    }
}

impl Default for ConditionalCommonCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionalCommonCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let mut parts = expr.children().skip(1).map(unparen);
            let (Some(Some(a)), Some(Some(b))) = (parts.next().map(Call::of), parts.next().map(Call::of))
            else {
                continue;
            };
            if a.name.text() != b.name.text() || a.arg_count() != b.arg_count() || a.arg_count() == 0 {
                continue;
            }
            let same_receiver = match (a.receiver, b.receiver) {
                (None, None) => true,
                (Some(x), Some(y)) => same_tokens(x, y),
                _ => false,
            };
            let differing = a.arguments().zip(b.arguments()).filter(|(x, y)| !same_tokens(*x, *y)).count();
            if same_receiver && differing == 1 {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(
                expr,
                "only one argument depends on the condition; the choice could go inside the call",
            )
            .emit();
        }
    }
}

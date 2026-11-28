use tx0_c::kind::{AMP2, BINARY_EXPR, PIPE2};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::operation;

/// `a || b && c` is `a || (b && c)`, since `&&` binds tighter; parentheses say which
/// grouping was meant.
pub(crate) struct MixedLogicalOperators(RuleInfo);

impl MixedLogicalOperators {
    pub(crate) fn new() -> Self {
        Self(info(
            "mixed-logical-operators",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`&&` and `||` are mixed without parentheses",
        ))
    }
}

impl Default for MixedLogicalOperators {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MixedLogicalOperators {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(BINARY_EXPR)
            .filter(|e| operation(*e).is_some_and(|o| o.op() == PIPE2))
            .filter(|e| {
                operation(*e).is_some_and(|o| {
                    [o.left, o.right]
                        .into_iter()
                        .any(|s| s.kind() == BINARY_EXPR && operation(s).is_some_and(|i| i.op() == AMP2))
                })
            })
            .collect();
        for expr in found {
            if super::as_written(&scopes, expr) {
                cx.report(expr, "`&&` and `||` are mixed here without parentheses").emit();
            }
        }
    }
}

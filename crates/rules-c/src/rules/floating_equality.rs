use tx0_c::kind::{BINARY_EXPR, EQ2, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{literal_token, operation, unparen};
use crate::types::{Base, type_of};

/// `if (a == b)` with `double` operands: results of floating arithmetic carry rounding
/// errors, so values that should be equal often differ in the last bit. A comparison within
/// a tolerance says what is meant. A comparison with a literal zero, which is exact, is
/// left alone.
pub(crate) struct FloatingEquality(RuleInfo);

impl FloatingEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "floating-equality",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "floating values are compared for exact equality",
        ))
    }
}

impl Default for FloatingEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatingEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == EQ2 || o.op() == NEQ) else { continue };
            let floating =
                |n| type_of(&scopes, n).is_some_and(|t| t.derived.is_empty() && t.base == Base::Floating);
            if !(floating(op.left) || floating(op.right)) {
                continue;
            }
            let zero = |n: tx0_syntax::SyntaxNode<'_>| {
                let n = unparen(n);
                constant(n) == Some(0)
                    || literal_token(n).is_none()
                        && n.text().iter().all(|c| b"0.fFlL".contains(c))
                        && n.kind() == tx0_c::kind::LITERAL
            };
            if zero(op.left) || zero(op.right) || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, "floating values are compared for exact equality")
                .note("rounding makes equal-looking values differ; compare within a tolerance")
                .emit();
        }
    }
}

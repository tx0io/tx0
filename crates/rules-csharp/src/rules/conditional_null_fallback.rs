use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::CONDITIONAL_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{is_null, one_line, operation, same_tokens, unparen};

use super::info;

/// `x != null ? x : fallback` and `x == null ? fallback : x` are `x ?? fallback`, which also
/// evaluates `x` only once.
pub(crate) struct ConditionalNullFallback(RuleInfo);

impl ConditionalNullFallback {
    pub(crate) fn new() -> Self {
        Self(info(
            "conditional-null-fallback",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression tests a value for `null` and falls back to another, which `??` says directly",
        ))
    }
}

impl Default for ConditionalNullFallback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionalNullFallback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["null"]) {
            return;
        }
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let mut parts = expr.children();
            let (Some(cond), Some(yes), Some(no)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            let Some(op) = operation(unparen(cond)) else { continue };
            let tested = if is_null(op.right) {
                op.left
            } else if is_null(op.left) {
                op.right
            } else {
                continue;
            };
            let kept = match op.operator {
                "!=" => yes,
                "==" => no,
                _ => continue,
            };
            if same_tokens(unparen(kept), unparen(tested)) {
                let shown = one_line(cx, tested);
                cx.report(expr, format!("this falls back when `{shown}` is null, which `??` says directly"))
                    .emit();
            }
        }
    }
}

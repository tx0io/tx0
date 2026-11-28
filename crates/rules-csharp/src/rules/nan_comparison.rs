use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, IDENT, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{one_line, operation, unparen};

/// `NaN` is not equal to anything, itself included, so `x == double.NaN` is always false and
/// `x != double.NaN` always true. `double.IsNaN(x)` tests what was meant.
pub(crate) struct NanComparison(RuleInfo);

impl NanComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "nan-comparison",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is compared with `NaN` using `==` or `!=`",
        ))
    }
}

impl Default for NanComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NanComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let Some(nan) = [op.left, op.right].into_iter().find(|side| is_nan(*side)) else { continue };
            let shown = one_line(cx, nan);
            let result = if op.operator == "==" { "false" } else { "true" };
            cx.report(expr, format!("comparing with `{shown}` is always {result}"))
                .note("use `double.IsNaN` or `float.IsNaN` to test for NaN")
                .emit();
        }
    }
}

/// Whether an expression is `double.NaN`, `float.NaN` or `Double.NaN` and the like.
fn is_nan(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() != MEMBER_ACCESS {
        return false;
    }
    let Some(last) = expr.child_tokens().filter(|t| t.kind() == IDENT).last() else { return false };
    let Some(receiver) = expr.first_child() else { return false };
    last.text() == b"NaN"
        && matches!(
            receiver.text(),
            b"double" | b"float" | b"Double" | b"Single" | b"System.Double" | b"System.Single"
        )
}

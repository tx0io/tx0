use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls_named, one_line, operation, string_value, unparen};

use super::info;

/// `s == ""` and `s.Equals("")` run a full string comparison; `s.Length == 0` reads one
/// field, and `string.IsNullOrEmpty(s)` also covers `null`.
pub(crate) struct EmptyStringComparison(RuleInfo);

impl EmptyStringComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-string-comparison",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a string is compared with `\"\"` or `string.Empty` to test whether it is empty",
        ))
    }
}

impl Default for EmptyStringComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyStringComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["\"\"", "Empty"]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if (op.operator == "==" || op.operator == "!=") && (empty(op.left) || empty(op.right)) {
                let shown = one_line(cx, expr);
                cx.report(expr, format!("`{shown}` compares whole strings to test for emptiness")).emit();
            }
        }
        for call in calls_named(cx, &["Equals"]) {
            if call.receiver.is_some() && call.arg_count() == 1 && call.arguments().next().is_some_and(empty)
            {
                cx.report(call.node, "`Equals(\"\")` compares whole strings to test for emptiness").emit();
            }
        }
    }
}

fn empty(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    string_value(expr).is_some_and(|s| s.is_empty())
        || expr.text() == b"string.Empty"
        || expr.text() == b"String.Empty"
}

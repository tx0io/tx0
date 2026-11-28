use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, IS_EXPR, PREFIX_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{one_line, operation, unparen};

use super::info;

/// On booleans, `&` and `|` evaluate both operands. In `x != null & x.Length > 0` the right
/// side runs even when `x` is null and throws. When both operands are comparisons, `&&` and
/// `||` are almost always what was meant; code that needs both sides evaluated for their
/// effects is a deliberate use.
pub(crate) struct EagerBooleanOperator(RuleInfo);

impl EagerBooleanOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "eager-boolean-operator",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two comparisons are joined with `&` or `|`, which evaluate both sides where `&&` and `||` would stop early",
        ))
    }
}

impl Default for EagerBooleanOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EagerBooleanOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &[" & ", " | "]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "&" && op.operator != "|" {
                continue;
            }
            if comparison(op.left) && comparison(op.right) {
                let shown = one_line(cx, expr);
                let short = if op.operator == "&" { "&&" } else { "||" };
                cx.report(expr, format!("`{shown}` evaluates both sides; `{short}` stops early")).emit();
            }
        }
    }
}

fn comparison(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == IS_EXPR {
        return true;
    }
    if expr.kind() == PREFIX_EXPR {
        return expr.first_token().is_some_and(|t| t.text() == b"!");
    }
    operation(expr)
        .is_some_and(|op| matches!(op.operator, "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||"))
}

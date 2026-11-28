use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{EXPR_STMT, FOR_STMT, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, SEQUENCE_EXPR};

use super::info;

/// `a[i++] = b[--j]` both changes variables and uses their old or new values, which readers
/// have to work out character by character. An increment as a statement of its own says
/// what happens and when.
///
/// Reported are `++` and `--` whose value is used, outside the update of a `for` loop.
pub(crate) struct IncrementInsideExpression(RuleInfo);

impl IncrementInsideExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "increment-inside-expression",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`++` or `--` is used inside a larger expression, where its effect and value are easy to misread",
        ))
    }
}

impl Default for IncrementInsideExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncrementInsideExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("++") && !cx.text().contains("--") {
            return;
        }
        for expr in cx.nodes_of(PREFIX_EXPR).chain(cx.nodes_of(POSTFIX_EXPR)) {
            if !expr.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2) {
                continue;
            }
            let mut node = expr;
            while let Some(parent) =
                node.parent().filter(|p| p.kind() == SEQUENCE_EXPR || p.kind() == tx0_ts::kind::PAREN_EXPR)
            {
                node = parent;
            }
            let statement = node.parent().is_some_and(|p| p.kind() == EXPR_STMT || p.kind() == FOR_STMT);
            if !statement {
                cx.report(expr, "this increment is part of a larger expression").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{AMP_AMP, AMP_CARET, BINARY_EXPR, CARET, GT, GT_EQ, LT, LT_EQ, NAME, PERCENT, PIPE_PIPE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{may_vary, operator, same_tokens, unparen};

/// `a && a`, `n % n`: an operator applied to the same operand twice gives a fixed or
/// redundant result, which usually means one side was meant to be something else.
///
/// Left out are the operators where a repeated operand is an idiom for floating-point
/// values, which cannot be told apart without types: `x != x` detects a NaN and `f - f` an
/// infinity, so `==`, `!=`, `-` and `/` are not checked. So are `|`, `&` and `+`, and
/// operands made only of literals, such as `8 / 8` in a table of constants.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "both operands of an operator are the same",
        ))
    }
}

impl Default for IdenticalOperands {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flagged = [AMP_AMP, PIPE_PIPE, LT, LT_EQ, GT, GT_EQ, PERCENT, CARET, AMP_CARET];
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(expr) else { continue };
            if !flagged.contains(&op) {
                continue;
            }
            let operands: Vec<SyntaxNode<'_>> = expr.children().collect();
            let [left, right] = operands.as_slice() else { continue };
            let (left, right) = (unparen(*left), unparen(*right));
            // Comparing the tokens stops at the first difference, so it goes first: in a long
            // chain the left operand is the whole chain before it.
            let names = || std::iter::once(left).chain(left.descendants()).any(|n| n.kind() == NAME);
            if same_tokens(left, right) && names() && !may_vary(left) {
                let operand = cx.text_of(left).to_owned();
                let op =
                    String::from_utf8_lossy(expr.child_tokens().next().map_or(b"" as &[u8], |t| t.text()))
                        .into_owned();
                cx.report(expr, format!("both operands of `{op}` are `{operand}`")).emit();
            }
        }
    }
}

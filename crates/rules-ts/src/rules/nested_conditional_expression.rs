use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CONDITIONAL_EXPR, PAREN_EXPR};

use super::info;

/// `a ? b : c ? d : e` packs a whole decision tree into one expression, and the reader has
/// to work out which `:` belongs to which `?`. An `if` chain, a `switch` or a lookup table
/// spells the cases out.
///
/// A conditional expression is reported when it is the condition or an outcome of another
/// one, also inside parentheses. One nested inside a function, an array, an object or a
/// call argument within the outer one is a separate expression and is left alone.
pub(crate) struct NestedConditionalExpression(RuleInfo);

impl NestedConditionalExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-conditional-expression",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression is an operand of another",
        ))
    }
}

impl Default for NestedConditionalExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedConditionalExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            if outer(expr).is_some() {
                cx.report(expr, "this conditional expression is nested in another").emit();
            }
        }
    }
}

/// The conditional expression that has `expr` as an operand, through parentheses.
fn outer(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let parent = expr.ancestors().find(|a| a.kind() != PAREN_EXPR)?;
    (parent.kind() == CONDITIONAL_EXPR).then_some(parent)
}

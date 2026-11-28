use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ARG_LIST, BINARY_EXPR, LAMBDA_EXPR, LITERAL, TEXT_BLOCK};

/// A text block spreads over several lines. As an operand of `+`, or in the middle of a
/// lambda, it splits the expression around it so that the parts are hard to see together;
/// in a variable or a constant of its own it reads as a unit.
///
/// Reported is a text block that is an operand of a binary operator or the body of a
/// lambda, or is passed as an argument inside a lambda.
pub(crate) struct TextBlockInExpression(RuleInfo);

impl TextBlockInExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "multiline-literal-in-operand",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a text block is an operand of a concatenation or sits inside a lambda, where its lines break up the expression",
        ))
    }
}

impl Default for TextBlockInExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TextBlockInExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            if literal.first_token().is_none_or(|t| t.kind() != TEXT_BLOCK) {
                continue;
            }
            let Some(parent) = literal.parent() else { continue };
            let in_lambda = parent.kind() == LAMBDA_EXPR
                || (parent.kind() == ARG_LIST
                    && crate::syntax::enclosing(literal).any(|a| a.kind() == LAMBDA_EXPR));
            if parent.kind() == BINARY_EXPR
                || in_lambda
                || literal.ancestors().any(|a| a.kind() == LAMBDA_EXPR) && parent.kind() == ARG_LIST
            {
                found.push(literal);
            }
        }
        for literal in found {
            cx.report(literal, "this text block sits inside a larger expression").emit();
        }
    }
}

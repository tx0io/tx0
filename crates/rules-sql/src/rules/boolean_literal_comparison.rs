use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BINARY_EXPR, EQ, FALSE_KW, NEQ, TRUE_KW};

use super::info;
use crate::syntax::{binary, literal_token};

/// `active = TRUE` compares a boolean with a boolean literal; the column alone, or `NOT`,
/// says the same.
pub(crate) struct BooleanLiteralComparison(RuleInfo);

impl BooleanLiteralComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-literal-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is compared with `TRUE` or `FALSE`",
        ))
    }
}

impl Default for BooleanLiteralComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanLiteralComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if b.op.kind() != EQ && b.op.kind() != NEQ {
                continue;
            }
            let boolean = |n| literal_token(n).is_some_and(|t| t.kind() == TRUE_KW || t.kind() == FALSE_KW);
            if boolean(b.left) || boolean(b.right) {
                super::report(cx, node, "comparing with a boolean literal; test the value itself").emit();
            }
        }
    }
}

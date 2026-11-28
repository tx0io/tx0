use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BINARY_EXPR, EQ, GT, GT_EQ, IF_STMT, JOIN_CONDITION, LT, LT_EQ, NEQ, WHERE_CLAUSE};

use super::info;
use crate::syntax::{binary, is_constant};

/// `WHERE 1 = 1`, `WHERE 1 = 0`, `IF 1 = 2`: a comparison of two constants decides nothing
/// at run time. It is usually scaffolding for appending conditions, or a disabled branch.
pub(crate) struct ConstantCondition(RuleInfo);

impl ConstantCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-condition",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a condition compares two constants",
        ))
    }
}

impl Default for ConstantCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if ![EQ, NEQ, LT, GT, LT_EQ, GT_EQ].contains(&b.op.kind())
                || !is_constant(b.left)
                || !is_constant(b.right)
            {
                continue;
            }
            let in_condition = node
                .ancestors()
                .any(|a| a.kind() == WHERE_CLAUSE || a.kind() == JOIN_CONDITION || a.kind() == IF_STMT);
            if in_condition {
                super::report(cx, node, "a comparison of constants decides nothing").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{
    ASSIGN_EXPR, DO_STMT, EXPR_STMT, FOR_INIT, FOR_UPDATE, LAMBDA_EXPR, PAREN_EXPR, WHILE_STMT,
};

/// `int n = count = next();` and `items[i] = j = 0` hide an assignment inside an
/// expression, where readers do not look for one, and make the order of effects matter.
/// The common `while ((line = reader.readLine()) != null)` is left alone.
///
/// Reported is an assignment whose value is used, other than in the condition of a loop.
pub(crate) struct NestedAssignment(RuleInfo);

impl NestedAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "embedded-assignment",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the value of an assignment feeds into a larger expression",
        ))
    }
}

impl Default for NestedAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let mut parent = expr.parent();
            while let Some(p) = parent.filter(|p| p.kind() == PAREN_EXPR) {
                parent = p.parent();
            }
            let Some(parent) = parent else { continue };
            let statement = [EXPR_STMT, FOR_INIT, FOR_UPDATE, LAMBDA_EXPR].contains(&parent.kind());
            let in_loop_condition =
                expr.ancestors().take_while(|a| a.kind() != tx0_java::kind::BLOCK).any(|a| {
                    a.kind() == WHILE_STMT || a.kind() == DO_STMT || a.kind() == tx0_java::kind::FOR_STMT
                });
            if !statement && !in_loop_condition {
                found.push((expr, "this assignment is used as a value inside another expression"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

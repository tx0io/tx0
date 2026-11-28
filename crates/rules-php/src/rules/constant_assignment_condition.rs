use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ELSEIF_CLAUSE, EQ, IF_STMT, LITERAL, WHILE_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{condition, one_line, operation, unparen};

/// `if ($status = 'done')`: a condition that assigns a literal is always true or always
/// false, and was almost always meant as the comparison `==`. Assigning the result of a
/// call, as `while ($row = next_row())`, is a common idiom and is left alone.
pub(crate) struct ConstantAssignmentCondition(RuleInfo);

impl ConstantAssignmentCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-assignment-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition assigns a literal instead of comparing with it",
        ))
    }
}

impl Rule for ConstantAssignmentCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let stmts: Vec<_> =
            [IF_STMT, ELSEIF_CLAUSE, WHILE_STMT].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for stmt in stmts {
            let Some(cond) = condition(stmt).map(unparen) else { continue };
            let Some(op) = operation(cond) else { continue };
            if op.op.kind() != EQ || unparen(op.right).kind() != LITERAL || cond.child_tokens().count() > 1 {
                continue;
            }
            let text = one_line(cx, cond);
            cx.report(cond, format!("the condition `{text}` assigns instead of comparing"))
                .note("an assignment of a literal is always true or always false; `==` or `===` was probably meant")
                .emit();
        }
    }
}

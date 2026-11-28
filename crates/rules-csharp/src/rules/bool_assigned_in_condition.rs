use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CONDITIONAL_EXPR, DO_STMT, FOR_STMT, IF_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{bool_value, condition, one_line, operation, unparen};

use super::info;

/// `if (done = true)` compiles in C# because the assignment yields a `bool`: the condition
/// stores `true` and is always true. The rule reports an `if`, `while`, `do` or `for`
/// condition, or the condition of a conditional expression, that is an assignment of a
/// boolean literal.
pub(crate) struct BoolAssignedInCondition(RuleInfo);

impl BoolAssignedInCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-assigned-in-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition assigns a boolean with `=` where a comparison with `==` was likely meant",
        ))
    }
}

impl Default for BoolAssignedInCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoolAssignedInCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["= true", "= false"]) {
            return;
        }
        let conditions = [IF_STMT, WHILE_STMT, DO_STMT, FOR_STMT]
            .into_iter()
            .flat_map(|k| cx.nodes_of(k))
            .filter_map(condition)
            .chain(cx.nodes_of(CONDITIONAL_EXPR).filter_map(tx0_syntax::SyntaxNode::first_child))
            .collect::<Vec<_>>();
        for cond in conditions {
            let cond = unparen(cond);
            let Some(op) = operation(cond) else { continue };
            if op.operator != "=" {
                continue;
            }
            if bool_value(op.right).is_none() {
                continue;
            }
            let shown = one_line(cx, cond);
            cx.report(cond, format!("`{shown}` assigns in a condition")).note("compare with `==`").emit();
        }
    }
}

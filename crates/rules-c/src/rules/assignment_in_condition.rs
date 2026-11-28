use tx0_c::kind::EQ;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::constant_assignment_condition::{condition_of, constant};
use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{one_line, operation};

/// `if (a = b)`: an assignment as the whole condition of an `if`, `while`, `do` or `for`
/// is often a comparison with one `=` missing. Where the assignment is meant, extra
/// parentheses say so, as in `while ((c = next()) != 0)` or `if ((p = find(x)))`, and the
/// rule leaves those alone.
///
/// Assignments of constants are found by `constant-assignment-condition` instead.
pub(crate) struct AssignmentInCondition(RuleInfo);

impl AssignmentInCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "assignment-in-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a condition is an assignment without parentheses that mark it as meant",
        ))
    }
}

impl Default for AssignmentInCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssignmentInCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in crate::syntax::nodes_of_kinds(
            cx,
            &[tx0_c::kind::IF_STMT, tx0_c::kind::WHILE_STMT, tx0_c::kind::DO_STMT, tx0_c::kind::FOR_STMT],
        ) {
            let Some(condition) = condition_of(stmt) else { continue };
            let Some(op) = operation(condition).filter(|o| o.op() == EQ) else { continue };
            if constant(op.right) || !as_written(&scopes, condition) {
                continue;
            }
            let (target, value) = (one_line(cx, op.left), one_line(cx, op.right));
            cx.report(condition, format!("the condition assigns `{value}` to `{target}`"))
                .note("write `==` for a comparison, or put the assignment in parentheses if it is meant")
                .emit();
        }
    }
}

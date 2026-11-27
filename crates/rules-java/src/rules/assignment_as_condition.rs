use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, CONDITIONAL_EXPR, DO_STMT, IF_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{one_line, operation, unparen};

/// `if (done = true)` assigns instead of comparing: the condition is always the assigned
/// value, and the variable changes as a side effect. Java accepts it only for `boolean`
/// variables, where `==` or the variable alone was meant.
///
/// Reported when the whole condition of an `if`, `while`, `do` or conditional expression
/// is a plain assignment; an assignment compared with something, as in
/// `while ((line = reader.readLine()) != null)`, is left alone.
pub(crate) struct AssignmentAsCondition(RuleInfo);

impl AssignmentAsCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "assignment-as-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the condition of an `if`, loop or `?:` is an assignment rather than a comparison",
        ))
    }
}

impl Default for AssignmentAsCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssignmentAsCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut statements: Vec<_> = cx
            .nodes_of(IF_STMT)
            .chain(cx.nodes_of(WHILE_STMT))
            .chain(cx.nodes_of(DO_STMT))
            .chain(cx.nodes_of(CONDITIONAL_EXPR))
            .collect();
        statements.sort_by_key(|n| n.text_range().start);
        for stmt in statements {
            let condition = if stmt.kind() == DO_STMT { stmt.children().nth(1) } else { stmt.first_child() };
            let Some(condition) = condition.map(unparen) else { continue };
            if condition.kind() != ASSIGN_EXPR || operation(condition).is_none_or(|op| op.operator != "=") {
                continue;
            }
            let text = one_line(cx, condition);
            cx.report(condition, format!("`{text}` assigns; the condition is always the assigned value"))
                .note("`==` compares")
                .emit();
        }
    }
}

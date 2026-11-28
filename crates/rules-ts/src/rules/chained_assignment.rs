use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ASSIGN_EXPR, DECLARATOR};

use super::info;
use crate::syntax::{operation, unparen};

/// `a = b = 0` assigns two variables in one expression, which is easy to misread as a
/// comparison or as declaring both: `const a = b = 0` declares `a` and assigns a `b` from
/// an outer scope, or creates a global.
///
/// Reported are assignments whose value is itself an assignment, and declarations whose
/// initializer is one.
pub(crate) struct ChainedAssignment(RuleInfo);

impl ChainedAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "chained-assignment",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the value of an assignment or declaration is another assignment",
        ))
    }
}

impl Default for ChainedAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ChainedAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR, DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for assignment in cx.nodes_of(ASSIGN_EXPR) {
            if operation(assignment).is_some_and(|op| unparen(op.right).kind() == ASSIGN_EXPR) {
                found.push(assignment);
            }
        }
        for declarator in cx.nodes_of(DECLARATOR) {
            let value = declarator.children().last().filter(|v| declarator.first_child() != Some(*v));
            if value.is_some_and(|v| unparen(v).kind() == ASSIGN_EXPR) {
                found.push(declarator);
            }
        }
        found.sort_by_key(|n| n.id().0);
        for node in found {
            cx.report(node, "this assigns more than one variable in a single expression").emit();
        }
    }
}

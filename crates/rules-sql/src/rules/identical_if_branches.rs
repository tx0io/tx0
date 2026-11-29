use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ELSE_CLAUSE, ELSIF_CLAUSE, IF_STMT, STMT_LIST};

use super::info;
use crate::syntax::same_code;

/// `IF c THEN x ELSE x END IF`: both branches do the same, so the condition decides
/// nothing. One of them was probably meant to differ.
pub(crate) struct IdenticalIfBranches(RuleInfo);

impl IdenticalIfBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-if-branches",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the branches of an `IF` and its `ELSE` are the same code",
        ))
    }
}

impl Default for IdenticalIfBranches {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalIfBranches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_STMT) {
            if node.child(ELSIF_CLAUSE).is_some() {
                continue;
            }
            let (Some(then), Some(otherwise)) =
                (node.child(STMT_LIST), node.child(ELSE_CLAUSE).and_then(|e| e.child(STMT_LIST)))
            else {
                continue;
            };
            if then.first_token().is_some() && same_code(then, otherwise) {
                super::report(cx, node, "both branches of this `IF` do the same").emit();
            }
        }
    }
}

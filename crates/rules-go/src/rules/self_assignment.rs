use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, EQ, EXPR_LIST, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{may_vary, same_tokens};

/// `x = x`: an assignment of a variable to itself does nothing, and usually stands for an
/// assignment to something else, such as a field of the same name.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is assigned to itself",
        ))
    }
}

impl Default for SelfAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.child_token(EQ).is_none() {
                continue;
            }
            let lists: Vec<SyntaxNode<'_>> = stmt.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [left, right] = lists.as_slice() else { continue };
            let (left, right): (Vec<_>, Vec<_>) = (left.children().collect(), right.children().collect());
            if left.len() != right.len() {
                continue;
            }
            for (l, r) in left.iter().zip(&right) {
                let blank = l.kind() == NAME && l.text() == b"_";
                if !blank && same_tokens(*l, *r) && !may_vary(*l) {
                    let target = cx.text_of(*l).to_owned();
                    cx.report(*l, format!("`{target}` is assigned to itself"))
                        .note("an assignment of a value to itself has no effect")
                        .emit();
                }
            }
        }
    }
}

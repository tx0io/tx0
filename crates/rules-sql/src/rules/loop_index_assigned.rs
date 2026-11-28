use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ASSIGN_STMT, DOT2, FOR_STMT, NAME_REF, STMT_LIST};

use super::info;
use crate::syntax::{is_name_token, normalize};

/// The index of a numeric `FOR` loop is read-only in PL/SQL and PL/pgSQL; assigning it is
/// rejected. A separate variable can hold a changed value.
pub(crate) struct LoopIndexAssigned(RuleInfo);

impl LoopIndexAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-index-assigned",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the index of a numeric `FOR` loop is assigned inside the loop",
        ))
    }
}

impl Default for LoopIndexAssigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopIndexAssigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(FOR_STMT) {
            if node.child_token(DOT2).is_none() {
                continue;
            }
            let Some(index) = node.child_tokens().nth(1).filter(|t| is_name_token(*t)) else { continue };
            let name = normalize(index.text());
            let Some(body) = node.child(STMT_LIST) else { continue };
            for assign in body.descendants().filter(|d| d.kind() == ASSIGN_STMT) {
                let Some(target) =
                    assign.first_child().filter(|t| t.kind() == NAME_REF && t.child_tokens().count() == 1)
                else {
                    continue;
                };
                if target.first_token().is_some_and(|t| normalize(t.text()) == name) {
                    super::report(cx, assign, format!("the loop index `{name}` cannot be assigned")).emit();
                }
            }
        }
    }
}

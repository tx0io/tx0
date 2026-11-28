use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{
    BLOCK, CONSTRUCTOR_DECL, CONTINUE_STMT, LAMBDA_EXPR, METHOD_DECL, NAME_TOKENS, RETURN_STMT,
};

use super::facts::remove_statement;
use crate::syntax::LOOPS;

/// `return;` at the end of a `void` method and `continue;` at the end of a loop body are
/// what happens anyway; they only add a line that readers stop at.
///
/// Reported is a `return` without a value as the last statement of a method, constructor
/// or lambda body, and a `continue` without a label as the last statement of a loop body.
/// The fix removes the statement.
pub(crate) struct RedundantJump(RuleInfo);

impl RedundantJump {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-final-jump",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "a return or continue is the last statement of its body and changes nothing",
        ))
    }
}

impl Default for RedundantJump {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantJump {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT, CONTINUE_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(RETURN_STMT) {
            if stmt.first_child().is_some() {
                continue;
            }
            let Some(block) = stmt.parent().filter(|b| b.kind() == BLOCK) else { continue };
            let last = block.children().last() == Some(stmt);
            let owner = block
                .parent()
                .is_some_and(|o| [METHOD_DECL, CONSTRUCTOR_DECL, LAMBDA_EXPR].contains(&o.kind()));
            if last && owner && block.children().count() > 1 {
                found.push((stmt, "this `return` is the last statement and changes nothing"));
            }
        }
        for stmt in cx.nodes_of(CONTINUE_STMT) {
            if stmt.child_tokens().any(|t| NAME_TOKENS.contains(t.kind())) {
                continue;
            }
            let Some(block) = stmt.parent().filter(|b| b.kind() == BLOCK) else { continue };
            let last = block.children().last() == Some(stmt);
            let in_loop = block.parent().is_some_and(|o| LOOPS.contains(&o.kind()));
            if last && in_loop && block.children().count() > 1 {
                found.push((stmt, "this `continue` is the last statement of the loop and changes nothing"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        let text = cx.text();
        for (node, message) in found {
            let edit = remove_statement(text, node);
            cx.report(node, message).fix(Applicability::Safe, "remove the statement", vec![edit]).emit();
        }
    }
}

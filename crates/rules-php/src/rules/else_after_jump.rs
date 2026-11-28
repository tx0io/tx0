use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BLOCK, ELSE_CLAUSE, ELSEIF_CLAUSE, IF_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::jumps;

/// `if ($x) { return 1; } else { ... }`: when the `if` branch ends with `return`, `throw`,
/// `break` or `continue`, the `else` is not needed, and its code can move up one level.
pub(crate) struct ElseAfterJump(RuleInfo);

impl ElseAfterJump {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-after-jump",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an else follows a branch that always leaves",
        ))
    }
}

impl Rule for ElseAfterJump {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.children().any(|c| c.kind() == ELSEIF_CLAUSE) {
                continue;
            }
            let Some(else_clause) = stmt.child(ELSE_CLAUSE) else { continue };
            if else_clause.first_child().is_some_and(|b| b.kind() == IF_STMT) {
                continue;
            }
            let Some(body) = stmt.children().nth(1) else { continue };
            let last = if body.kind() == BLOCK { body.children().last() } else { Some(body) };
            if last.is_some_and(jumps) {
                found.push(else_clause);
            }
        }
        for node in found {
            let symbol = crate::symbol(node);
            cx.report_span(
                crate::syntax::keyword_span(node),
                symbol,
                "this else follows a branch that always leaves",
            )
            .note("drop the else and move its code up one level")
            .emit();
        }
    }
}

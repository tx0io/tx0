use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BLOCK, COLON_BLOCK, CONDITIONAL_EXPR, ELSE_CLAUSE, IF_STMT, QUESTION};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{if_branches, recovered, same_tokens_any_case, snippet};

/// `if ($c) { f(); } else { f(); }` and `$c ? $a : $a`: when every branch does the same,
/// the condition decides nothing, and one of the branches was probably meant to differ.
/// Empty branches are left to the rules about empty blocks.
pub(crate) struct IdenticalBranches(RuleInfo);

impl IdenticalBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-branches",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "every branch of a conditional does the same",
        ))
    }
}

fn empty(body: SyntaxNode<'_>) -> bool {
    matches!(body.kind(), BLOCK | COLON_BLOCK) && body.first_child().is_none()
}

impl Rule for IdenticalBranches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.parent().is_some_and(|p| p.kind() == ELSE_CLAUSE) || recovered(stmt) {
                continue;
            }
            let (bodies, has_else) = if_branches(stmt);
            if !has_else || bodies.len() < 2 || bodies.iter().any(|b| empty(*b) || b.kind() == IF_STMT) {
                continue;
            }
            if bodies[1..].iter().all(|b| same_tokens_any_case(bodies[0], *b)) {
                let at = stmt.first_child().unwrap_or(stmt);
                cx.report(at, "every branch of this `if` does the same")
                    .note("the condition makes no difference; one branch was probably meant to differ")
                    .emit();
            }
        }
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<_> = expr.children().collect();
            // `$a ?: $b` has no middle operand.
            if parts.len() != 3 || expr.child_tokens().filter(|t| t.kind() == QUESTION).count() != 1 {
                continue;
            }
            if same_tokens_any_case(parts[1], parts[2]) && !recovered(expr) {
                let text = snippet(parts[1]);
                cx.report(expr, format!("both results of the conditional are `{text}`"))
                    .note("the condition makes no difference")
                    .emit();
            }
        }
    }
}

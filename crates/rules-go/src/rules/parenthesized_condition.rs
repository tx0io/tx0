use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{COMPOSITE_LIT, FOR_STMT, IF_STMT, PAREN_EXPR, SWITCH_STMT};
use tx0_rule::{Context, Rule, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::If;

/// `if (x > 0) {`: Go's syntax needs no parentheses around conditions, and `gofmt` keeps
/// them, so they stay as a habit from other languages that adds noise.
///
/// The whole condition must be one parenthesized expression. A condition containing a
/// composite literal keeps its parentheses, since without them the opening brace of the
/// literal would be read as the start of the block. The fix removes the parentheses and is
/// safe.
pub(crate) struct ParenthesizedCondition(RuleInfo);

impl ParenthesizedCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "parenthesized-condition",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the condition of an `if`, `for` or `switch` is wrapped in parentheses that Go does not need",
        ))
    }
}

impl Default for ParenthesizedCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParenthesizedCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut conditions: Vec<SyntaxNode<'_>> = Vec::new();
        for stmt in cx.nodes_of(IF_STMT) {
            if let Some(parts) = If::of(stmt) {
                conditions.push(parts.condition);
            }
        }
        for kind in [FOR_STMT, SWITCH_STMT] {
            for stmt in cx.nodes_of(kind) {
                conditions.extend(stmt.children().filter(|c| c.kind() == PAREN_EXPR));
            }
        }
        conditions.sort_by_key(|c| c.text_range().start);
        for condition in conditions {
            if condition.kind() != PAREN_EXPR || condition.descendants().any(|d| d.kind() == COMPOSITE_LIT) {
                continue;
            }
            let Some(inner) = condition.first_child() else { continue };
            let inner = cx.text_of(inner).to_owned();
            cx.report(condition, "the parentheses around this condition are not needed")
                .fix(Applicability::Safe, "remove the parentheses", vec![replace(condition, inner)])
                .emit();
        }
    }
}

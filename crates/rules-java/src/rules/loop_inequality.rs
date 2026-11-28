use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{FOR_STMT, FOR_UPDATE, NAME_REF, NEQ, POSTFIX_EXPR, PREFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{operation, unparen};

/// `for (int i = 0; i != n; i++)` stops only when `i` hits `n` exactly. If the counter can
/// step over the bound, because it starts past it or moves by more than one, the loop never
/// ends; `i < n` ends it either way.
///
/// Reported when the condition compares with `!=` a counter that the update moves with `++`
/// or `--`.
pub(crate) struct LoopInequality(RuleInfo);

impl LoopInequality {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-inequality",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a counting loop ends on `!=` instead of `<` or `>`",
        ))
    }
}

impl Default for LoopInequality {
    fn default() -> Self {
        Self::new()
    }
}

/// The names the update of a `for` statement moves with `++` or `--`.
fn stepped(update: SyntaxNode<'_>) -> Vec<&[u8]> {
    update
        .children()
        .filter(|e| e.kind() == POSTFIX_EXPR || e.kind() == PREFIX_EXPR)
        .filter_map(tx0_syntax::SyntaxNode::first_child)
        .filter(|n| n.kind() == NAME_REF)
        .map(tx0_syntax::SyntaxNode::text)
        .collect()
}

impl Rule for LoopInequality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(update) = stmt.child(FOR_UPDATE) else { continue };
            let counters = stepped(update);
            if counters.is_empty() {
                continue;
            }
            let condition = stmt
                .children()
                .find(|c| c.kind() == tx0_java::kind::BINARY_EXPR && c.child_token(NEQ).is_some());
            let Some(condition) = condition else { continue };
            let Some(op) = operation(condition) else { continue };
            let names = [unparen(op.left), unparen(op.right)];
            if names.iter().any(|n| n.kind() == NAME_REF && counters.contains(&n.text())) {
                found.push(condition);
            }
        }
        for condition in found {
            cx.report(condition, "this loop ends only when its counter equals the bound exactly").emit();
        }
    }
}

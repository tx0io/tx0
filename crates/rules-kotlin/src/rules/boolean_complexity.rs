use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::syntax::*;

/// A condition with many operators is hard to read and to get right; naming parts of it with
/// variables or functions says what each part means. Counts the operators of the outermost
/// Boolean expression. The maximum is the parameter `max`, 4 by default.
pub(crate) struct BooleanComplexity(RuleInfo);

impl BooleanComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "complex-boolean-expression",
            Tier::Strict,
            &["maintainability"],
            "a condition combines more `&&` and `||` operators than the configured maximum",
            &[("max", 4, "the most `&&` and `||` operators a condition may have")],
        ))
    }
}

impl Default for BooleanComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        for node in cx.nodes_of(BINARY_EXPR) {
            if !logical(node) {
                continue;
            }
            let outer = node
                .parent()
                .is_some_and(|p| logical(p) || p.kind() == PAREN_EXPR && p.parent().is_some_and(logical));
            if outer {
                continue;
            }
            let count = node
                .descendants()
                .filter(|n| {
                    logical(*n)
                        && !n
                            .ancestors()
                            .take_while(|a| a.id() != node.id())
                            .any(|a| matches!(a.kind(), LAMBDA_EXPR | CALL_EXPR))
                })
                .count();
            if count > max {
                cx.report(
                    node,
                    format!("the condition has {count} `&&` and `||` operators, more than {max}"),
                )
                .note("name parts of it with variables or functions")
                .emit();
            }
        }
    }
}

fn logical(node: SyntaxNode<'_>) -> bool {
    node.kind() == BINARY_EXPR && operator(node).is_some_and(|op| matches!(op.kind(), AMP2 | PIPE2))
}

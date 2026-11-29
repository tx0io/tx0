use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A line break ends a statement in Kotlin, so in
///
/// ```kotlin
/// val total = base
///     - discount
/// ```
///
/// `- discount` is a statement of its own and `total` is `base`. A binary operator other
/// than `.`, `?.`, `?:`, `&&` and `||` has to end the line to continue the expression.
pub(crate) struct DiscardedUnary(RuleInfo);

impl DiscardedUnary {
    pub(crate) fn new() -> Self {
        Self(info(
            "unary-operator-on-own-line",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `-` or `+` expression on the line after an assignment is a statement of its own, and its value is dropped",
        ))
    }
}

impl Default for DiscardedUnary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DiscardedUnary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(PREFIX_EXPR) {
            let Some(op) = node.first_token() else { continue };
            if !matches!(op.kind(), MINUS | PLUS) || !is_discarded(node) {
                continue;
            }
            // Builders overload unary plus on calls and strings, as in `+"text"`; the line
            // break trap needs a value, and a statement before it whose value it continues.
            let Some(operand) = node.first_child() else { continue };
            if !matches!(operand.kind(), NAME_REF | DOT_EXPR | LITERAL | PAREN_EXPR | INDEX_EXPR) {
                continue;
            }
            let continues = previous_sibling(node).is_some_and(|p| {
                p.kind() == ASSIGNMENT || p.kind() == PROPERTY_DECL && initializer(p).is_some()
            });
            if !continues {
                continue;
            }
            cx.report(node, format!("the value of `{}` is dropped", snippet(node)))
                .note("to continue the expression on the line before, end that line with the operator")
                .emit();
        }
    }
}

/// The node before `node` under the same parent.
fn previous_sibling(node: tx0_syntax::SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxNode<'_>> {
    let parent = node.parent()?;
    parent.children().take_while(|c| c.id() != node.id()).last()
}

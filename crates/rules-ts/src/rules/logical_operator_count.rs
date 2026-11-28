use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{AMP2, BINARY_EXPR, PAREN_EXPR, PIPE2, QUESTION2};

use super::{info, shape};

/// A long chain of `&&`, `||` and `??` packs many conditions into one expression, and
/// mixing them makes it easy to misread which operands belong together. Naming parts of it
/// with variables or a function makes the intent visible.
///
/// The operators are counted over the whole chain, through parentheses, so `(a && b) ||
/// (c && d)` has three. Operators inside a call argument, a function or any other operand
/// start a chain of their own. The chain is reported once, where it starts. The limit is
/// the parameter `max` (4 by default).
pub(crate) struct LogicalOperatorCount(RuleInfo);

impl LogicalOperatorCount {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "logical-operator-count",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "an expression chains more `&&`, `||` and `??` operators than the configured maximum",
        );
        info.params = vec![shape::integer_param("max", 4, "the most logical operators in one expression")];
        Self(info)
    }
}

impl Default for LogicalOperatorCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LogicalOperatorCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !is_logical(expr) || chain_parent(expr).is_some_and(is_logical) {
                continue;
            }
            let count = operators(expr);
            if count <= max {
                continue;
            }
            let message = format!("this expression has {count} logical operators, more than {max}");
            cx.report(expr, message).emit();
        }
    }
}

fn is_logical(node: SyntaxNode<'_>) -> bool {
    node.kind() == BINARY_EXPR && node.child_tokens().any(|t| [AMP2, PIPE2, QUESTION2].contains(&t.kind()))
}

/// The nearest ancestor that is not a pair of parentheses.
fn chain_parent(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| a.kind() != PAREN_EXPR)
}

/// The logical operators in a chain, through parentheses.
fn operators(root: SyntaxNode<'_>) -> usize {
    let mut count = 0;
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == PAREN_EXPR {
            stack.extend(node.first_child());
        } else if is_logical(node) {
            count += 1;
            stack.extend(node.children());
        }
    }
    count
}

use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, PAREN_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{enclosing_body, operation};

/// A long chain of `&&` and `||` hides which combination of cases it accepts. Naming parts
/// of it, in variables or methods, makes each part checkable on its own. The maximum is the
/// parameter `max_operators`, 4 by default.
pub(crate) struct ComplexCondition(RuleInfo);

impl ComplexCondition {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "complex-condition",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a condition combines more `&&` and `||` operators than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_operators".to_owned(),
            default: ParamValue::Integer(4),
            description: "the most `&&` and `||` operators one expression may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for ComplexCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComplexCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_operators")).unwrap_or(usize::MAX);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !logical(expr) || expr.parent().is_some_and(|p| logical(unparen_up(p))) {
                continue;
            }
            let count = 1 + expr
                .descendants()
                .skip(1)
                .filter(|n| {
                    logical(*n)
                        && enclosing_body(*n).map(tx0_syntax::SyntaxNode::id)
                            == enclosing_body(expr).map(tx0_syntax::SyntaxNode::id)
                })
                .count();
            if count > max {
                cx.report(
                    expr,
                    format!("this condition has {count} `&&` and `||` operators, more than {max}"),
                )
                .emit();
            }
        }
    }
}

fn logical(node: SyntaxNode<'_>) -> bool {
    node.kind() == BINARY_EXPR && operation(node).is_some_and(|o| o.operator == "&&" || o.operator == "||")
}

/// The node, or the expression around it when it is a parenthesized expression.
fn unparen_up(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut node = node;
    while node.kind() == PAREN_EXPR {
        match node.parent() {
            Some(p) => node = p,
            None => break,
        }
    }
    node
}

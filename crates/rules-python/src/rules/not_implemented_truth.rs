use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    AND_KW, ASSERT_STMT, BINARY_EXPR, CONDITIONAL_EXPR, ELIF_CLAUSE, IF_STMT, NAME, NOT_KW, OR_KW,
    UNARY_EXPR, WHILE_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;

/// `if NotImplemented:`, `NotImplemented or fallback`: `NotImplemented` is
/// the value comparison and arithmetic methods return to let the other operand try. Its
/// truth value was always true, has been deprecated since Python 3.9 and raises
/// `TypeError` since Python 3.14. A condition on it never means what it says.
///
/// Reported is the name `NotImplemented`, as the builtin, used as a condition of `if`,
/// `elif`, `while`, `assert` or a conditional expression, or as an operand of `not`,
/// `and` or `or`.
pub(crate) struct NotImplementedTruth(RuleInfo);

impl NotImplementedTruth {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-implemented-truth",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the truth value of `NotImplemented` is taken",
        ))
    }
}

impl Default for NotImplementedTruth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotImplementedTruth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NAME])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for name in cx.nodes_of(NAME) {
            if name.text() != b"NotImplemented" || !in_boolean_context(name) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.builtin(name) != Some("NotImplemented") {
                continue;
            }
            cx.report(
                name,
                "`NotImplemented` is used as a truth value, which raises `TypeError` since Python 3.14",
            )
            .note("compare it with `is NotImplemented` instead")
            .emit();
        }
    }
}

fn in_boolean_context(name: SyntaxNode<'_>) -> bool {
    let mut node = name;
    while let Some(parent) = node.parent() {
        if parent.kind() != tx0_python::kind::PAREN_EXPR {
            break;
        }
        node = parent;
    }
    let Some(parent) = node.parent() else { return false };
    let first = parent.first_child() == Some(node);
    match parent.kind() {
        k if k == IF_STMT || k == ELIF_CLAUSE || k == WHILE_STMT || k == ASSERT_STMT => first,
        k if k == CONDITIONAL_EXPR => parent.children().nth(1) == Some(node),
        k if k == UNARY_EXPR => parent.first_token().is_some_and(|t| t.kind() == NOT_KW),
        k if k == BINARY_EXPR => {
            let logical = parent.child_token(AND_KW).is_some() || parent.child_token(OR_KW).is_some();
            // The last operand of `and` and `or` is the value, not a condition.
            logical && first
        }
        _ => false,
    }
}

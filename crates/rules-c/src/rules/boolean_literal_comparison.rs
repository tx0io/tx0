use tx0_c::kind::{BINARY_EXPR, EQ2, FALSE_KW, LITERAL, NAME_REF, NEQ, TRUE_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `if (done == true)`: the comparison adds nothing to `if (done)`, and with a value that
/// is not exactly 0 or 1 it is wrong, since `2 == true` is false.
pub(crate) struct BooleanLiteralComparison(RuleInfo);

impl BooleanLiteralComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-literal-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is compared with `true` or `false`",
        ))
    }
}

impl Default for BooleanLiteralComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanLiteralComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == EQ2 || o.op() == NEQ) else { continue };
            if !(boolean(&scopes, op.left) || boolean(&scopes, op.right)) || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, "a value is compared with a boolean literal")
                .note("test the value itself, or its negation")
                .emit();
        }
    }
}

/// Whether an operand is `true` or `false`, as a keyword or the macros of `stdbool.h`.
fn boolean(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    if node.kind() == LITERAL {
        return node.first_token().is_some_and(|t| t.kind() == TRUE_KW || t.kind() == FALSE_KW);
    }
    node.kind() == NAME_REF
        && (node.text() == b"true" || node.text() == b"false")
        && !scopes.mentions(node.text())
}

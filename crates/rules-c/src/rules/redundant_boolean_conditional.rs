use tx0_c::kind::{CONDITIONAL_EXPR, FALSE_KW, LITERAL, NAME_REF, TRUE_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `ok ? true : false` is `ok` converted to a truth value, and `ok ? false : true` is
/// `!ok`; the conditional says it in a longer way.
pub(crate) struct RedundantBooleanConditional(RuleInfo);

impl RedundantBooleanConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-boolean-conditional",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression chooses between `true` and `false`",
        ))
    }
}

impl Default for RedundantBooleanConditional {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantBooleanConditional {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<_> = expr.children().collect();
            let [_, yes, no] = parts.as_slice() else { continue };
            let (Some(a), Some(b)) = (boolean(&scopes, *yes), boolean(&scopes, *no)) else { continue };
            if a == b || !as_written(&scopes, expr) {
                continue;
            }
            let instead = if a { "the condition itself" } else { "the negated condition" };
            cx.report(
                expr,
                format!("this conditional chooses between `true` and `false`; {instead} says the same"),
            )
            .emit();
        }
    }
}

/// The value of a `true` or `false` operand.
fn boolean(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> Option<bool> {
    let node = unparen(node);
    let text = node.text();
    let literal = node.kind() == LITERAL
        && node.first_token().is_some_and(|t| t.kind() == TRUE_KW || t.kind() == FALSE_KW);
    let named = node.kind() == NAME_REF && (text == b"true" || text == b"false") && !scopes.mentions(text);
    (literal || named).then(|| text == b"true")
}

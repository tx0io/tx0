use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{AMP, BANG_EQ, BINARY_EXPR, EQ_EQ, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{is_nil, operator, unparen};

/// `if &cfg != nil`: taking the address of a variable or a composite literal always gives
/// a pointer that is not nil, so the comparison has a fixed result. The check was usually
/// meant for the variable itself, or for a pointer it holds.
///
/// Reported are comparisons with `==` or `!=` between the predeclared `nil` and an
/// expression of the form `&x`.
pub(crate) struct AddressComparedWithNil(RuleInfo);

impl AddressComparedWithNil {
    pub(crate) fn new() -> Self {
        Self(info(
            "address-compared-with-nil",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the address of a value is compared with nil, which it never is",
        ))
    }
}

impl Default for AddressComparedWithNil {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AddressComparedWithNil {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(expr).filter(|op| *op == EQ_EQ || *op == BANG_EQ) else { continue };
            let operands: Vec<_> = expr.children().map(unparen).collect();
            let [left, right] = operands.as_slice() else { continue };
            let address =
                |n: &tx0_syntax::SyntaxNode<'_>| n.kind() == UNARY_EXPR && n.child_token(AMP).is_some();
            let taken = if address(left) && is_nil(&scopes, *right) {
                *left
            } else if address(right) && is_nil(&scopes, *left) {
                *right
            } else {
                continue;
            };
            let shown = cx.text_of(taken).to_owned();
            let always = if op == EQ_EQ { "false" } else { "true" };
            cx.report(expr, format!("`{shown}` is never nil, so this comparison is always {always}")).emit();
        }
    }
}

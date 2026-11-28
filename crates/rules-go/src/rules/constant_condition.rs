use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG, IF_STMT, NAME, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{If, unparen};

/// `if false { ... }` or `if true { ... } else { ... }`: the condition never changes, so
/// one branch is dead code. Usually it was switched off while debugging and left behind,
/// and code that should run, or should not, is affected.
///
/// The condition must be the predeclared `true` or `false`, possibly negated or in
/// parentheses. A named constant is not reported, since toggling behavior with a constant
/// is a deliberate way to compile code in or out.
pub(crate) struct ConstantCondition(RuleInfo);

impl ConstantCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `if` tests the constant `true` or `false`, so one of its branches never runs",
        ))
    }
}

impl Default for ConstantCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(parts) = If::of(stmt) else { continue };
            let Some(value) = constant(&scopes, parts.condition) else { continue };
            let message = if value {
                "this condition is always true, so the `else` never runs"
            } else {
                "this condition is always false, so the branch never runs"
            };
            cx.report(parts.condition, message).emit();
        }
    }
}

/// The value of a condition that is `true` or `false`, possibly negated.
fn constant(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<bool> {
    let expr = unparen(expr);
    if expr.kind() == UNARY_EXPR && expr.child_token(BANG).is_some() {
        return constant(scopes, expr.first_child()?).map(|v| !v);
    }
    if expr.kind() != NAME {
        return None;
    }
    match scopes.resolve(expr) {
        Target::Builtin("true") => Some(true),
        Target::Builtin("false") => Some(false),
        _ => None,
    }
}

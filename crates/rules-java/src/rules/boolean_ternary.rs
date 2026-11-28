use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{
    ARG_LIST, ASSIGN_EXPR, BINARY_EXPR, CONDITIONAL_EXPR, DECLARATOR, FALSE_KW, INSTANCEOF_EXPR, LITERAL,
    PAREN_EXPR, RETURN_STMT, TRUE_KW,
};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{one_line, unparen};
use crate::types::{Type, type_of};

/// `ready ? true : false` is `ready`, and `ready ? false : true` is `!ready`: the
/// conditional adds nothing but words.
///
/// The fix replaces the expression with the condition, negated where needed. It is
/// offered when the condition is a primitive `boolean`; for a `Boolean` the conditional
/// also unboxes, and nothing is offered.
pub(crate) struct BooleanTernary(RuleInfo);

impl BooleanTernary {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-ternary",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression chooses between `true` and `false`",
        ))
    }
}

impl Default for BooleanTernary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanTernary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let mut parts = expr.children();
            let (Some(condition), Some(then), Some(otherwise)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let negate = if keyword(then, TRUE_KW) && keyword(otherwise, FALSE_KW) {
                false
            } else if keyword(then, FALSE_KW) && keyword(otherwise, TRUE_KW) {
                true
            } else {
                continue;
            };
            let text = one_line(cx, condition);
            let simple =
                ![BINARY_EXPR, ASSIGN_EXPR, INSTANCEOF_EXPR, CONDITIONAL_EXPR].contains(&condition.kind());
            let replacement = match (negate, simple) {
                (false, _) => cx.text_of(condition).to_owned(),
                (true, true) => format!("!{}", cx.text_of(condition)),
                (true, false) => format!("!({})", cx.text_of(condition)),
            };
            let shown = if negate { format!("!({text})") } else { text };
            let report = cx.report(expr, format!("this conditional is just `{shown}`"));
            // Where the conditional is a whole value, the replacement needs no parentheses.
            let whole = expr
                .parent()
                .is_some_and(|p| [PAREN_EXPR, ARG_LIST, DECLARATOR, RETURN_STMT].contains(&p.kind()));
            if type_of(&scopes, condition) == Some(Type::Boolean) && whole {
                report.fix(Applicability::Safe, "use the condition", vec![replace(expr, replacement)]).emit();
            } else {
                report.emit();
            }
        }
    }
}

fn keyword(expr: SyntaxNode<'_>, kind: SyntaxKind) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == kind)
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BANG, BINARY_EXPR, CONDITIONAL_EXPR, IN_KW, INSTANCEOF_KW, PREFIX_EXPR};

use super::info;
use crate::syntax::{Constant, constant, operation, unparen};

/// `c ? true : false` is a long way to write `!!c`, and `c ? false : true` one to write
/// `!c`: a conditional expression tests the truth of its condition the same way `!` does.
/// When the condition is already a boolean, such as a comparison, it can stand alone.
///
/// The fix is safe in every case: it writes the condition alone when it is a comparison,
/// `instanceof`, `in` or a negation, and otherwise converts it with `!!` or `!`.
pub(crate) struct BooleanTernary(RuleInfo);

impl BooleanTernary {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-ternary",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression picks between `true` and `false`",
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
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<_> = expr.children().collect();
            let [condition, yes, no] = parts.as_slice() else { continue };
            let (Some(Constant::Bool(yes)), Some(Constant::Bool(no))) = (constant(*yes), constant(*no))
            else {
                continue;
            };
            if yes == no {
                continue;
            }
            let text = cx.text_of(*condition);
            let wrapped = if is_primary(*condition) { text.to_owned() } else { format!("({text})") };
            let replacement = match (yes, is_boolean(*condition)) {
                (true, true) => text.to_owned(),
                (true, false) => format!("!!{wrapped}"),
                (false, _) => format!("!{wrapped}"),
            };
            let message = if yes {
                "this conditional expression gives the truth of its condition"
            } else {
                "this conditional expression gives the negated truth of its condition"
            };
            cx.report(expr, message)
                .fix(Applicability::Safe, format!("write `{replacement}`"), vec![replace(expr, replacement)])
                .emit();
        }
    }
}

/// Whether an expression is a boolean by its syntax: a comparison, `instanceof`, `in` or
/// a negation.
fn is_boolean(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == PREFIX_EXPR {
        return expr.first_token().is_some_and(|t| t.kind() == BANG);
    }
    if expr.kind() == BINARY_EXPR {
        if expr.child_tokens().any(|t| t.kind() == INSTANCEOF_KW || t.kind() == IN_KW) {
            return true;
        }
        return operation(expr)
            .is_some_and(|op| matches!(op.operator, "==" | "!=" | "===" | "!==" | "<" | ">" | "<=" | ">="));
    }
    false
}

/// Whether an expression can take a prefix operator without parentheses.
pub(super) fn is_primary(expr: SyntaxNode<'_>) -> bool {
    use tx0_ts::kind::{
        ARRAY_EXPR, CALL_EXPR, INDEX_EXPR, LITERAL, MEMBER_EXPR, NAME_REF, NON_NULL_EXPR, OBJECT_EXPR,
        PAREN_EXPR, TEMPLATE_EXPR, THIS_EXPR,
    };
    [
        NAME_REF,
        MEMBER_EXPR,
        INDEX_EXPR,
        CALL_EXPR,
        PAREN_EXPR,
        LITERAL,
        THIS_EXPR,
        ARRAY_EXPR,
        OBJECT_EXPR,
        TEMPLATE_EXPR,
        NON_NULL_EXPR,
    ]
    .contains(&expr.kind())
}

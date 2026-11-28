use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{
    BINARY_EXPR, FALSE_KW, FIELD_ACCESS, LITERAL, METHOD_CALL, NAME_REF, PAREN_EXPR, TRUE_KW,
};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{operation, recovered, unparen};
use crate::types::{Type, type_of};

/// `if (done == true)` says `if (done)` at more length, and `done == false` says `!done`.
///
/// The fix drops the comparison. For a primitive `boolean` it is safe. For a `Boolean`
/// that may be null both forms throw, but the fixed one no longer unboxes where the value
/// is used as an object, so the fix is offered as unsafe when the type is not known to be
/// `boolean`.
pub(crate) struct BoolLiteralComparison(RuleInfo);

impl BoolLiteralComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-literal-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is compared with `true` or `false`",
        ))
    }
}

impl Default for BoolLiteralComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoolLiteralComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (left, right) = (op.left, op.right);
            let (value, literal) = match (truth(left), truth(right)) {
                (None, Some(b)) => (left, b),
                (Some(b), None) => (right, b),
                _ => continue,
            };
            if recovered(expr) {
                continue;
            }
            let keep = (op.operator == "==") == literal;
            let text = cx.text_of(value);
            let replacement = if keep {
                text.to_owned()
            } else if atomic(value) {
                format!("!{text}")
            } else {
                format!("!({text})")
            };
            let applicability = if type_of(&scopes, value) == Some(Type::Boolean) {
                Applicability::Safe
            } else {
                Applicability::Unsafe
            };
            let written = cx.text_of(expr).split_whitespace().collect::<Vec<_>>().join(" ");
            let shown = replacement.split_whitespace().collect::<Vec<_>>().join(" ");
            cx.report(expr, format!("`{written}` can be written `{shown}`"))
                .fix(applicability, "drop the comparison", vec![replace(expr, replacement)])
                .emit();
        }
    }
}

/// The value of a `true` or `false` literal.
fn truth(expr: SyntaxNode<'_>) -> Option<bool> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    match expr.first_token()?.kind() {
        k if k == TRUE_KW => Some(true),
        k if k == FALSE_KW => Some(false),
        _ => None,
    }
}

/// Whether `!` can be put before an expression without parentheses.
fn atomic(expr: SyntaxNode<'_>) -> bool {
    [NAME_REF, METHOD_CALL, FIELD_ACCESS, PAREN_EXPR, LITERAL].contains(&expr.kind())
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, LITERAL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{one_line, operation, unparen};
use crate::types::declared_type;

/// `done == true` is `done`, and `done == false` is `!done`. Values that may be nullable
/// booleans, where the comparison handles null, are left alone: only variables declared as
/// `bool` are considered.
pub(crate) struct BoolLiteralComparison(RuleInfo);

impl BoolLiteralComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-literal-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a boolean is compared with `true` or `false`",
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

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            for (value, literal) in [(op.left, op.right), (op.right, op.left)] {
                if (literal.text() == b"true" || literal.text() == b"false")
                    && literal.kind() == LITERAL
                    && declared_type(unparen(value)).as_deref() == Some("bool")
                {
                    let shown = one_line(cx, expr);
                    cx.report(expr, format!("`{shown}` compares a boolean with a literal")).emit();
                }
            }
        }
    }
}

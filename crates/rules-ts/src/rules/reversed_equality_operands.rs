use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::BINARY_EXPR;

use super::info;
use crate::syntax::{constant, operation};

/// `if ("admin" === role)` puts the constant first, which reads backwards: one asks whether
/// the role is admin, not whether admin is the role. The order guarded against `=` typos in
/// languages without a linter; in JavaScript `if (role = "admin")` is reported anyway.
///
/// Reported are equality comparisons whose left operand is a literal and whose right one
/// is not. The fix, which is safe since equality is symmetric, swaps the operands.
pub(crate) struct ReversedEqualityOperands(RuleInfo);

impl ReversedEqualityOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "reversed-equality-operands",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an equality comparison puts the literal before the value it tests",
        ))
    }
}

impl Default for ReversedEqualityOperands {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReversedEqualityOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for comparison in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(comparison) else { continue };
            if !matches!(op.operator, "===" | "!==" | "==" | "!=") {
                continue;
            }
            if constant(op.left).is_none() || constant(op.right).is_some() {
                continue;
            }
            let left = cx.text_of(op.left).to_owned();
            let right = cx.text_of(op.right).to_owned();
            let (l, r) = (op.left.text_range(), op.right.text_range());
            let edits = vec![
                Edit { span: Span::new(l.start, l.end), replacement: right },
                Edit { span: Span::new(r.start, r.end), replacement: left },
            ];
            cx.report(comparison, "the literal comes first in this comparison; put the tested value first")
                .fix(Applicability::Safe, "swap the operands", edits)
                .emit();
        }
    }
}

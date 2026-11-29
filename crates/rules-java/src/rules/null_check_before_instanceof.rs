use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{BINARY_EXPR, INSTANCEOF_EXPR, LITERAL, NULL_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::has_comment;
use crate::syntax::{may_vary, operation, same_tokens, unparen};

/// `value != null && value instanceof Name` checks for `null` twice: `instanceof` is false
/// for `null` already. The extra test makes a reader wonder which case it guards against,
/// and there is none. The fix removes the first check.
pub(crate) struct NullCheckBeforeInstanceof(RuleInfo);

impl NullCheckBeforeInstanceof {
    pub(crate) fn new() -> Self {
        Self(info(
            "instanceof-covers-null",
            Tier::All,
            Level::Warning,
            &["style"],
            "a value is compared with `null` right before an `instanceof` test that covers it",
        ))
    }
}

impl Default for NullCheckBeforeInstanceof {
    fn default() -> Self {
        Self::new()
    }
}

/// The operand compared with `null` by `x != null`, either way round.
fn not_null_operand(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let op = operation(unparen(expr)).filter(|o| o.operator == "!=")?;
    let is_null = |n: SyntaxNode<'_>| {
        let n = unparen(n);
        n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == NULL_KW)
    };
    if is_null(op.right) {
        Some(unparen(op.left))
    } else if is_null(op.left) {
        Some(unparen(op.right))
    } else {
        None
    }
}

impl Rule for NullCheckBeforeInstanceof {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "&&") else { continue };
            // The rightmost operand of the left side, so that `a && x != null && x instanceof T` counts.
            let left = unparen(op.left);
            let check = match operation(left).filter(|o| o.operator == "&&") {
                Some(inner) => inner.right,
                None => left,
            };
            let Some(operand) = not_null_operand(check) else { continue };
            let test = unparen(op.right);
            if test.kind() != INSTANCEOF_EXPR {
                continue;
            }
            let Some(tested) = test.first_child().map(unparen) else { continue };
            if same_tokens(operand, tested) && !may_vary(operand) {
                found.push((expr, check, test, left == check));
            }
        }
        for (expr, check, test, whole) in found {
            let text = cx.text_of(check).to_owned();
            let report = cx.report(check, format!("`{text}` is implied by the `instanceof` test after it"));
            if whole && !has_comment(expr) {
                let span = Span::new(check.text_range().start, test.text_range().start);
                report
                    .fix(
                        Applicability::Safe,
                        "remove the null check",
                        vec![Edit { span, replacement: String::new() }],
                    )
                    .emit();
            } else {
                report.emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ASSIGN_EXPR, BINARY_EXPR, NAME_REF};

use super::info;
use crate::syntax::{operation, unparen};

/// `total = total + price` names the variable twice where `total += price` says the same
/// once, and makes the reader compare both sides to see that they are the same variable.
///
/// Reported are assignments to a plain variable whose value is a binary expression with
/// that variable as the left operand and one of `+`, `-`, `*`, `/`, `%`, `**`, `<<`,
/// `>>`, `>>>`, `&`, `|` or `^`. The fix, which is safe since the variable is evaluated
/// the same way, writes the compound operator.
pub(crate) struct CompoundAssignmentCandidate(RuleInfo);

impl CompoundAssignmentCandidate {
    pub(crate) fn new() -> Self {
        Self(info(
            "compound-assignment-candidate",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable is assigned the result of an operation on itself, written out in full",
        ))
    }
}

impl Default for CompoundAssignmentCandidate {
    fn default() -> Self {
        Self::new()
    }
}

const OPERATORS: [&str; 12] = ["+", "-", "*", "/", "%", "**", "<<", ">>", ">>>", "&", "|", "^"];

impl Rule for CompoundAssignmentCandidate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assignment in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assignment).filter(|op| op.operator == "=") else { continue };
            if op.left.kind() != NAME_REF {
                continue;
            }
            let value = unparen(op.right);
            if value.kind() != BINARY_EXPR || value != op.right {
                continue;
            }
            let Some(inner) = operation(value).filter(|i| OPERATORS.contains(&i.operator)) else { continue };
            if unparen(inner.left).kind() != NAME_REF || unparen(inner.left).text() != op.left.text() {
                continue;
            }
            let name = String::from_utf8_lossy(op.left.text()).into_owned();
            let compound = format!("{}=", inner.operator);
            let replacement = format!("{name} {compound} {}", cx.text_of(inner.right));
            let range = assignment.text_range();
            cx.report(
                assignment,
                format!("`{name} = {name} {} ...` can be written with `{compound}`", inner.operator),
            )
            .fix(
                Applicability::Safe,
                format!("write `{compound}`"),
                vec![Edit { span: Span::new(range.start, range.end), replacement }],
            )
            .emit();
        }
    }
}

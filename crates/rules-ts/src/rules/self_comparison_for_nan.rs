use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{BINARY_EXPR, NAME_REF};

use super::identical_operands::asserted;
use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{has_name, may_vary, one_line, operation, recovered, same_tokens, unparen};

/// `x !== x` and `x === x`: comparing a value with itself is true, or false, for every
/// value except NaN, so the comparison is a test for NaN. Written that way it is easy to
/// misread, and `Number.isNaN(x)` says the same directly.
///
/// The idiom is old and deliberate, which is why this rule is a matter of style. The fix,
/// to `Number.isNaN(x)` or `!Number.isNaN(x)`, keeps behaviour when the operand is a
/// variable, which is read once instead of twice, and `Number` is the global one. Operands
/// that call, construct, await or assign anything may give different values each time and
/// are left alone, and so are comparisons in assertions.
pub(crate) struct SelfComparisonForNan(RuleInfo);

impl SelfComparisonForNan {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-comparison-for-nan",
            Tier::All,
            Level::Warning,
            &["style"],
            "a value is compared with itself to test for NaN",
        ))
    }
}

impl Default for SelfComparisonForNan {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfComparisonForNan {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let negated = match op.operator {
                "!==" | "!=" => false,
                "===" | "==" => true,
                _ => continue,
            };
            let (left, right) = (unparen(op.left), unparen(op.right));
            if !has_name(left)
                || !same_tokens(left, right)
                || may_vary(left)
                || asserted(expr)
                || recovered(expr)
            {
                continue;
            }
            let operand = one_line(cx, left);
            let test = format!("{}Number.isNaN({operand})", if negated { "!" } else { "" });
            let message = format!(
                "`{}` tests whether `{operand}` is NaN; `{test}` says so directly",
                one_line(cx, expr)
            );
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let fixable = left.kind() == NAME_REF
                && scopes.resolve_name_at(expr, b"Number") == Target::Global("Number");
            let report = cx.report(expr, message);
            if fixable {
                report.fix(Applicability::Safe, format!("use `{test}`"), vec![replace(expr, test)]).emit();
            } else {
                report.emit();
            }
        }
    }
}

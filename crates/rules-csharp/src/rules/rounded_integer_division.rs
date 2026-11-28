use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls_named, int_value, one_line, operation, unparen};
use crate::types::{is_integral, type_of};

use super::info;

/// `Math.Ceiling(a / b)` with two integers divides first, in integers, and drops the
/// fraction; the rounding then has nothing left to round, so `Math.Ceiling(7 / 2)` is 3, not
/// 4. Converting an operand to `double` or `decimal` first, or rounding with integer
/// arithmetic, gives the intended value. The rule reports a call whose argument is a
/// division of two operands declared as integers or written as integer literals, not both
/// literals.
pub(crate) struct RoundedIntegerDivision(RuleInfo);

impl RoundedIntegerDivision {
    pub(crate) fn new() -> Self {
        Self(info(
            "rounded-integer-division",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an integer division is rounded with `Math.Ceiling`, `Floor`, `Round` or `Truncate`, after its fraction is already gone",
        ))
    }
}

impl Default for RoundedIntegerDivision {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RoundedIntegerDivision {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Ceiling", "Floor", "Round", "Truncate"]) {
            if !call.receiver_is(&["Math", "System.Math", "MathF"]) {
                continue;
            }
            let Some(arg) = call.arguments().next() else { continue };
            let arg = unparen(arg);
            let Some(op) = operation(arg) else { continue };
            if op.operator != "/" || !integral(op.left) || !integral(op.right) {
                continue;
            }
            if int_value(op.left).is_some() && int_value(op.right).is_some() {
                continue;
            }
            let shown = one_line(cx, arg);
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(
                call.node,
                format!("`{shown}` divides integers, so `Math.{name}` has no fraction left to round"),
            )
            .note("convert an operand to `double` or `decimal` before dividing")
            .emit();
        }
    }
}

fn integral(expr: SyntaxNode<'_>) -> bool {
    int_value(expr).is_some() || type_of(expr).is_some_and(|t| is_integral(&t))
}

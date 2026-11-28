use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{ARG_LIST, DECLARATOR, EXPR_STMT, PAREN_EXPR, RETURN_STMT, SPREAD_ELEMENT};

use super::boolean_ternary::is_primary;
use super::{calls, info};
use crate::scope::Scopes;

/// `Math.pow(base, exponent)` is written `base ** exponent` since ES2016, an operator that
/// reads like the formula and also works on bigints.
///
/// Reported are calls of `Math.pow` on the global `Math` with two arguments. The fix,
/// which is safe, writes `**`, with parentheses around operands and the result where
/// precedence needs them.
pub(crate) struct MathPowCall(RuleInfo);

impl MathPowCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "math-pow-call",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`Math.pow` raises a number to a power where `**` would",
        ))
    }
}

impl Default for MathPowCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MathPowCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["pow"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["pow"]) {
            if calls::receiver(call).is_none_or(|r| scopes.global(r) != Some("Math")) {
                continue;
            }
            let args = calls::args(call);
            let [base, exponent] = args.as_slice() else { continue };
            if base.kind() == SPREAD_ELEMENT || exponent.kind() == SPREAD_ELEMENT {
                continue;
            }
            let operand =
                |n| if is_primary(n) { cx.text_of(n).to_owned() } else { format!("({})", cx.text_of(n)) };
            let power = format!("{} ** {}", operand(*base), operand(*exponent));
            let alone = call.parent().is_some_and(|p| {
                [ARG_LIST, DECLARATOR, EXPR_STMT, PAREN_EXPR, RETURN_STMT].contains(&p.kind())
            });
            let replacement = if alone { power } else { format!("({power})") };
            cx.report(call, "`Math.pow` can be written with `**`")
                .fix(Applicability::Safe, "write `**`", vec![replace(call, replacement)])
                .emit();
        }
    }
}

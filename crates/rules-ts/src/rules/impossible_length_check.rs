use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::BINARY_EXPR;

use super::info;
use crate::syntax::{Constant, constant, member, one_line, operation, recovered};

/// `items.length >= 0`, `list.size >= 0`: a length or size is never negative, so the test
/// always holds. Usually `> 0` was meant.
///
/// The operand must be a member access named `length` or `size` compared with the literal
/// `0`, on either side. `size < 0`, always false for collections, is left alone: it is
/// also how code validates a `size` read from untrusted data.
pub(crate) struct ImpossibleLengthCheck(RuleInfo);

impl ImpossibleLengthCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-length-check",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a length or size is tested for being at least 0, which always holds",
        ))
    }
}

impl Default for ImpossibleLengthCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleLengthCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let zero = |e| constant(e) == Some(Constant::Number(0.0));
            let size = |e| member(e).is_some_and(|(_, name)| name == "length" || name == "size");
            // Normalize to `size OP 0`.
            let operator = if size(op.left) && zero(op.right) {
                op.operator
            } else if zero(op.left) && size(op.right) {
                match op.operator {
                    "<" => ">",
                    ">" => "<",
                    "<=" => ">=",
                    ">=" => "<=",
                    _ => continue,
                }
            } else {
                continue;
            };
            if operator != ">=" {
                continue;
            }
            let always = "true";
            if recovered(expr) {
                continue;
            }
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`{shown}` is always {always}, since a length is never negative")).emit();
        }
    }
}

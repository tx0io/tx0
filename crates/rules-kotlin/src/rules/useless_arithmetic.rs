use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `x * 1`, `x / 1` and `x - 0` give `x`. They are often left over from an edit, or stand
/// for a factor that was meant to be something else. A leading `1 *`, as in
/// `1 * 60 * 1000`, is a common way to write a unit and is left alone.
pub(crate) struct UselessArithmetic(RuleInfo);

impl UselessArithmetic {
    pub(crate) fn new() -> Self {
        Self(info(
            "arithmetic-identity",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a value is multiplied or divided by 1, or 0 is subtracted from it",
        ))
    }
}

impl Default for UselessArithmetic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UselessArithmetic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            let Some((_, right)) = operands(node) else { continue };
            let one = |e| is_literal(e, &[INT_LITERAL]) && int_value(e) == Some(1);
            let zero = |e| is_literal(e, &[INT_LITERAL]) && int_value(e) == Some(0);
            let what = match op.kind() {
                STAR if one(right) => "multiplying by 1",
                SLASH if one(right) => "dividing by 1",
                MINUS if zero(right) => "subtracting 0",
                _ => continue,
            };
            cx.report(node, format!("{what} gives the same value")).emit();
        }
    }
}

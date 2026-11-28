use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{AMP_AMP, BANG_EQ, BINARY_EXPR, GT, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, int_value, is_builtin_call, is_nil, operator, unparen};

/// `if s != nil && len(s) > 0`: the length of a nil slice or map is 0, so the nil check
/// adds nothing that `len(s) > 0` does not already say.
///
/// Reported is `x != nil && len(x) > 0` or `x != nil && len(x) != 0` for the same variable.
pub(crate) struct NilCheckBeforeLen(RuleInfo);

impl NilCheckBeforeLen {
    pub(crate) fn new() -> Self {
        Self(info(
            "nil-check-before-len",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is checked against nil before its length, which is 0 for nil anyway",
        ))
    }
}

impl Default for NilCheckBeforeLen {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NilCheckBeforeLen {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("len(") || !cx.text().contains("nil") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if operator(expr) != Some(AMP_AMP) {
                continue;
            }
            let mut operands = expr.children();
            let (Some(left), Some(right)) = (operands.next().map(unparen), operands.next().map(unparen))
            else {
                continue;
            };
            if operator(left) != Some(BANG_EQ)
                || !matches!(operator(right), Some(op) if op == GT || op == BANG_EQ)
            {
                continue;
            }
            let mut nil_test = left.children();
            let (Some(var), Some(nil)) = (nil_test.next().map(unparen), nil_test.next()) else { continue };
            let mut len_test = right.children();
            let (Some(len), Some(zero)) = (len_test.next().map(unparen), len_test.next()) else { continue };
            if var.kind() != NAME || !is_nil(&scopes, nil) || int_value(zero) != Some(0) {
                continue;
            }
            if is_builtin_call(&scopes, len, "len")
                && arguments(len).first().is_some_and(|a| unparen(*a).text() == var.text())
            {
                cx.report(
                    left,
                    format!("`len({})` is 0 for nil, so this check adds nothing", cx.text_of(var)),
                )
                .emit();
            }
        }
    }
}

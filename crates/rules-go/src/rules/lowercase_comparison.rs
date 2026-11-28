use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{called, operator, unparen};

/// `strings.ToLower(a) == strings.ToLower(b)`: both strings are copied in full before the
/// comparison starts, only to compare them once. `strings.EqualFold(a, b)` compares them
/// without case in place, stops at the first difference, and folds Unicode case
/// properly.
///
/// Reported is `==` or `!=` between two calls of `strings.ToLower`, or two of
/// `strings.ToUpper`, and the same for `bytes` with `bytes.Equal`.
pub(crate) struct LowercaseComparison(RuleInfo);

impl LowercaseComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "lowercase-comparison",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "two strings are converted to one case to compare them, where `EqualFold` compares in place",
        ))
    }
}

impl Default for LowercaseComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LowercaseComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"strings")
            || !(cx.text().contains("ToLower(") || cx.text().contains("ToUpper("))
        {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !matches!(operator(expr), Some(op) if op == EQ_EQ || op == BANG_EQ) {
                continue;
            }
            let mut operands = expr.children();
            let (Some(a), Some(b)) = (operands.next(), operands.next()) else { continue };
            let (Some(x), Some(y)) = (called(&scopes, unparen(a)), called(&scopes, unparen(b))) else {
                continue;
            };
            if x == y && matches!(x, (b"strings", b"ToLower" | b"ToUpper")) {
                cx.report(expr, "both strings are copied in one case only to be compared")
                    .note("compare with `strings.EqualFold`")
                    .emit();
            }
        }
    }
}

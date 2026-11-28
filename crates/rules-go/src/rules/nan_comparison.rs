use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ, GT, GT_EQ, LT, LT_EQ};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{called, operator, unparen};

/// `x == math.NaN()`: NaN is not equal to anything, itself included, and every ordered
/// comparison with it is false, so the comparison has the same result whatever `x` is.
/// `math.IsNaN(x)` tells whether a number is NaN.
///
/// Reported are comparisons with `==`, `!=`, `<`, `<=`, `>` or `>=` where one operand is
/// a call of `NaN` of the package `math`, resolved through the imports.
pub(crate) struct NanComparison(RuleInfo);

impl NanComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "nan-comparison",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a number is compared with `math.NaN()`, which gives the same result for every number",
        ))
    }
}

impl Default for NanComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NanComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR]).imports(&["math"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"math") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(expr) else { continue };
            if ![EQ_EQ, BANG_EQ, LT, LT_EQ, GT, GT_EQ].contains(&op) {
                continue;
            }
            let nan =
                expr.children().any(|operand| called(&scopes, unparen(operand)) == Some((b"math", b"NaN")));
            if !nan {
                continue;
            }
            let always = if op == BANG_EQ { "true" } else { "false" };
            cx.report(expr, format!("a comparison with NaN is always {always}"))
                .note("use `math.IsNaN` to test for NaN")
                .emit();
        }
    }
}

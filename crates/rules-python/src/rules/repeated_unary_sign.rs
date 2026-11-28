use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{MINUS, PLUS, UNARY_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// Python has no increment or decrement operator: `++count` is `+(+count)` and `--count` is
/// `-(-count)`, both equal to `count`. As a statement it does nothing; in an expression it
/// hides the intent. `count += 1` or `count -= 1` was meant.
pub(crate) struct RepeatedUnarySign(RuleInfo);

impl RepeatedUnarySign {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-unary-sign",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`++x` or `--x` is written, which Python reads as two signs that leave the value unchanged",
        ))
    }
}

impl Default for RepeatedUnarySign {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedUnarySign {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("++") && !cx.text().contains("--") {
            return;
        }
        for expr in cx.nodes_of(UNARY_EXPR) {
            let Some(op) = expr.first_token().filter(|t| t.kind() == PLUS || t.kind() == MINUS) else {
                continue;
            };
            let Some(inner) = expr.first_child().filter(|c| c.kind() == UNARY_EXPR) else { continue };
            let same = inner.first_token().is_some_and(|t| t.kind() == op.kind());
            let adjacent = inner.text_range().start == op.text_range().end;
            if same && adjacent && expr.parent().is_none_or(|p| p.kind() != UNARY_EXPR) {
                let text = if op.kind() == PLUS {
                    "`++` is two unary plus signs, not an increment"
                } else {
                    "`--` is two minus signs, not a decrement"
                };
                cx.report(expr, text).emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, int_value, one_line, operation, unparen};

use super::info;

/// `IndexOf` returns -1 when nothing is found and 0 when the match is at the start, so
/// `s.IndexOf(x) > 0` treats a match at the start as no match. `>= 0`, or `Contains`, tests
/// for any match. Code that means "found, but not at the start" is a deliberate use and can
/// be suppressed.
pub(crate) struct IndexOfAboveZero(RuleInfo);

impl IndexOfAboveZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-of-above-zero",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of `IndexOf` is tested with `> 0`, which misses a match at the first position",
        ))
    }
}

impl Default for IndexOfAboveZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexOfAboveZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["IndexOf"]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let call = match op.operator {
                ">" if int_value(op.right) == Some(0) => op.left,
                "<" if int_value(op.left) == Some(0) => op.right,
                _ => continue,
            };
            let Some(call) = Call::of(unparen(call)) else { continue };
            if !(call.named("IndexOf") || call.named("IndexOfAny")) || call.receiver.is_none() {
                continue;
            }
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`{shown}` treats a match at position 0 as no match"))
                .note("compare with `>= 0`")
                .emit();
        }
    }
}

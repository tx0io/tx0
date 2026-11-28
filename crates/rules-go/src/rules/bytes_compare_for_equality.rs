use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value, operator, unparen};

/// `bytes.Compare(a, b) == 0`: `Compare` orders its arguments, while the comparison only
/// asks whether they are equal, which `bytes.Equal(a, b)` says directly and may answer
/// sooner, for instance when the lengths differ.
///
/// Reported is `==` or `!=` between a call of `bytes.Compare` and the literal `0`. The fix
/// writes `bytes.Equal`, negated for `!=`, and is safe.
pub(crate) struct BytesCompareForEquality(RuleInfo);

impl BytesCompareForEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "bytes-compare-for-equality",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`bytes.Compare` is compared with zero only to test equality, which `bytes.Equal` does",
        ))
    }
}

impl Default for BytesCompareForEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BytesCompareForEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"bytes") || !cx.text().contains("Compare(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let negated = match operator(expr) {
                Some(op) if op == EQ_EQ => false,
                Some(op) if op == BANG_EQ => true,
                _ => continue,
            };
            let mut operands = expr.children();
            let (Some(a), Some(b)) = (operands.next(), operands.next()) else { continue };
            let call = if int_value(b) == Some(0) {
                unparen(a)
            } else if int_value(a) == Some(0) {
                unparen(b)
            } else {
                continue;
            };
            if called(&scopes, call) != Some((b"bytes", b"Compare")) {
                continue;
            }
            let Some(callee) = call.first_child() else { continue };
            let package = cx.text_of(callee).trim_end_matches("Compare").to_owned();
            let args: Vec<_> = arguments(call).into_iter().map(|a| cx.text_of(a).to_owned()).collect();
            let [x, y] = &args[..] else { continue };
            let bang = if negated { "!" } else { "" };
            let replacement = format!("{bang}{package}Equal({x}, {y})");
            let range = expr.text_range();
            cx.report(expr, "only equality is tested; `bytes.Equal` says that")
                .fix(
                    Applicability::Safe,
                    "use `bytes.Equal`",
                    vec![Edit { span: Span::new(range.start, range.end), replacement }],
                )
                .emit();
        }
    }
}

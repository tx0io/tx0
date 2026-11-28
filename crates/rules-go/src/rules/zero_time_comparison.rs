use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, COMPOSITE_LIT, EQ_EQ, LITERAL_VALUE};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{operator, unparen};

/// `if t == (time.Time{})`: `==` compares the location and the monotonic clock reading of
/// a `time.Time` as well as the instant, so the zero instant in another location is not
/// equal to `time.Time{}`. `t.IsZero()` asks for the instant alone.
///
/// Reported are comparisons with `==` or `!=` of a value with the composite literal
/// `time.Time{}`, resolved through the imports.
pub(crate) struct ZeroTimeComparison(RuleInfo);

impl ZeroTimeComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "zero-time-comparison",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a time is compared with `time.Time{}` instead of asking `IsZero`",
        ))
    }
}

impl Default for ZeroTimeComparison {
    fn default() -> Self {
        Self::new()
    }
}

fn zero_time(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == COMPOSITE_LIT
        && expr.first_child().is_some_and(|t| scopes.imported(t) == Some((b"time", b"Time")))
        && expr.child(LITERAL_VALUE).is_some_and(|v| v.children().next().is_none())
}

impl Rule for ZeroTimeComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"time") || !cx.text().contains("Time{}") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !matches!(operator(expr), Some(op) if op == EQ_EQ || op == BANG_EQ) {
                continue;
            }
            if expr.children().any(|e| zero_time(&scopes, e)) {
                cx.report(expr, "the comparison also compares location and clock reading")
                    .note("use `IsZero()`")
                    .emit();
            }
        }
    }
}

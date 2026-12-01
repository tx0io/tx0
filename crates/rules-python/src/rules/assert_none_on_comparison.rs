use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{AND_KW, BINARY_EXPR, CALL_EXPR, COMPARE_EXPR, NAME, NOT_KW, OR_KW, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, method_call};
use crate::syntax::unparen;

/// `self.assertIsNotNone(count == 0)` passes for any `count`: a comparison gives `True` or
/// `False`, never `None`, so the assertion checks nothing (and `assertIsNone` of it fails
/// every time). `assertEqual(count, 0)` or `assertTrue(count == 0)` was meant.
///
/// Reported is a call of `assertIsNone` or `assertIsNotNone` on `self` whose first
/// argument is a comparison or a `not` expression.
pub(crate) struct AssertNoneOnComparison(RuleInfo);

impl AssertNoneOnComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-none-on-comparison",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`assertIsNone` or `assertIsNotNone` is given a comparison, which is never `None`",
        ))
    }
}

impl Default for AssertNoneOnComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertNoneOnComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["assertIsNone(", "assertIsNotNone("])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method)) = method_call(call) else { continue };
            let outcome = match method {
                b"assertIsNotNone" => "passes",
                b"assertIsNone" => "fails",
                _ => continue,
            };
            if receiver.kind() != NAME || receiver.text() != b"self" {
                continue;
            }
            let Some(value) = Args::of(call).and_then(|a| a.positional.first().copied()) else { continue };
            if !boolean(unparen(value)) {
                continue;
            }
            let method = String::from_utf8_lossy(method).into_owned();
            cx.report(
                value,
                format!("this is `True` or `False`, never `None`, so `{method}` always {outcome}"),
            )
            .note("to check the comparison, use `assertTrue` or `assertEqual`")
            .emit();
        }
    }
}

/// Whether an expression gives a `bool` by its form.
fn boolean(expr: SyntaxNode<'_>) -> bool {
    match expr.kind() {
        k if k == COMPARE_EXPR => true,
        k if k == UNARY_EXPR => expr.child_token(NOT_KW).is_some(),
        k if k == BINARY_EXPR => {
            (expr.child_token(AND_KW).is_some() || expr.child_token(OR_KW).is_some())
                && expr.children().all(|c| boolean(unparen(c)))
        }
        _ => false,
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, DECORATOR};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{arguments, callee, qualified};
use crate::scope::Scopes;

use super::info;

/// A skipped test that does not say why stays skipped long after the reason went away,
/// since no one knows when it may run again. Reported are `pytest.mark.skip`,
/// `pytest.mark.xfail` and `pytest.skip()` without a reason, given by position or as
/// `reason=`.
pub(crate) struct SkipWithoutReason(RuleInfo);

impl SkipWithoutReason {
    pub(crate) fn new() -> Self {
        Self(info(
            "skip-without-reason",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a test is skipped or marked as an expected failure without a reason",
        ))
    }
}

impl Default for SkipWithoutReason {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SkipWithoutReason {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECORATOR, CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for decorator in cx.nodes_of(DECORATOR) {
            let Some(expr) = decorator.first_child() else { continue };
            if !expr.text().ends_with(b"skip") && !expr.text().ends_with(b"xfail") && expr.kind() != CALL_EXPR
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let (path, has_args) = if expr.kind() == CALL_EXPR {
                (callee(scopes, expr), !arguments(expr).is_empty())
            } else if expr.kind() == ATTRIBUTE_EXPR {
                (qualified(scopes, expr), false)
            } else {
                continue;
            };
            if has_args {
                continue;
            }
            let message = match path.as_deref() {
                Some("pytest.mark.skip") => "this test is skipped without a reason",
                Some("pytest.mark.xfail") => "this test is expected to fail without a reason",
                _ => continue,
            };
            cx.report(expr, message).emit();
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_none_or(|c| !c.text().ends_with(b"skip")) || !arguments(call).is_empty()
            {
                continue;
            }
            if call.parent().is_some_and(|p| p.kind() == DECORATOR) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if callee(scopes, call).as_deref() == Some("pytest.skip") {
                cx.report(call, "this test is skipped without a reason").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, CALL_EXPR, DECORATOR};
use tx0_rule::{Context, Rule};

use crate::pytest::fixtures;

use super::info;

/// `@pytest.fixture` and `@pytest.fixture()` mean the same. Using both in one file makes
/// readers wonder whether the difference matters; the first form in the file sets the style
/// and the other is reported.
pub(crate) struct FixtureParenthesesMixed(RuleInfo);

impl FixtureParenthesesMixed {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixture-parentheses-mixed",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a file writes `@pytest.fixture` both with and without empty parentheses",
        ))
    }
}

impl Default for FixtureParenthesesMixed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FixtureParenthesesMixed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let mut styles = Vec::new();
        for def in fixtures(cx, &mut scopes) {
            for decorator in def.children().filter(|c| c.kind() == DECORATOR) {
                let Some(expr) = decorator.first_child() else { continue };
                if !matches!(
                    crate::api::last_name(if expr.kind() == CALL_EXPR {
                        expr.first_child().unwrap_or(expr)
                    } else {
                        expr
                    }),
                    Some(b"fixture")
                ) {
                    continue;
                }
                let empty = expr.kind() == CALL_EXPR
                    && expr.child(ARG_LIST).is_some_and(|a| a.first_child().is_none());
                if expr.kind() == CALL_EXPR && !empty {
                    continue;
                }
                styles.push((decorator, empty));
            }
        }
        let Some(&(_, first)) = styles.first() else { return };
        for (decorator, empty) in styles {
            if empty != first {
                let message = if empty {
                    "this file writes `@pytest.fixture` without parentheses elsewhere"
                } else {
                    "this file writes `@pytest.fixture()` with parentheses elsewhere"
                };
                cx.report(decorator, message).emit();
            }
        }
    }
}

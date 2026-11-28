use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{is_true, keyword};
use crate::pytest::fixtures;

use super::info;

/// An autouse fixture applies to tests that do not name it; with `params` it also multiplies
/// each of them by the number of parameters. Test counts grow without any sign at the tests,
/// and failures are reported against tests that never asked for the fixture.
pub(crate) struct AutouseFixtureWithParams(RuleInfo);

impl AutouseFixtureWithParams {
    pub(crate) fn new() -> Self {
        Self(info(
            "autouse-fixture-with-params",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a pytest fixture is both `autouse` and parametrized, so every test in its scope runs once per parameter without saying so",
        ))
    }
}

impl Default for AutouseFixtureWithParams {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AutouseFixtureWithParams {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for def in fixtures(cx, &mut scopes) {
            for decorator in def.children().filter(|c| c.kind() == tx0_python::kind::DECORATOR) {
                let Some(call) = decorator.first_child().filter(|c| c.kind() == tx0_python::kind::CALL_EXPR)
                else {
                    continue;
                };
                let autouse = keyword(call, b"autouse").is_some_and(is_true);
                if autouse && let Some(params) = keyword(call, b"params") {
                    cx.report(params, "this autouse fixture runs every test in its scope once per parameter")
                        .emit();
                }
            }
        }
    }
}

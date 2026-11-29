use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::qualified;
use crate::defs::decorators;
use crate::pytest::fixtures;

use super::info;

/// Marks such as `pytest.mark.usefixtures`, `skip` or `parametrize` select and configure tests;
/// on a fixture function they are ignored, and recent pytest versions reject them. The mark
/// belongs on the tests that use the fixture.
pub(crate) struct MarkOnFixture(RuleInfo);

impl MarkOnFixture {
    pub(crate) fn new() -> Self {
        Self(info(
            "mark-on-fixture",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a pytest mark is applied to a fixture, where marks have no effect",
        ))
    }
}

impl Default for MarkOnFixture {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MarkOnFixture {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("mark") {
            return;
        }
        let mut scopes = None;
        let defs = fixtures(cx, &mut scopes);
        let Some(scopes) = scopes.as_ref() else { return };
        for def in defs {
            for decorator in decorators(def) {
                if qualified(scopes, decorator).is_some_and(|q| q.starts_with("pytest.mark.")) {
                    cx.report(decorator, "a mark on a fixture has no effect").emit();
                }
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{ATTRIBUTE_EXPR, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::qualified;
use crate::scope::Scopes;

use super::info;

/// `pytest.fixture` has supported `yield` since pytest 3.0; `yield_fixture` was kept as a
/// deprecated alias and removed in pytest 8. The fix renames it and is safe.
pub(crate) struct PytestYieldFixture(RuleInfo);

impl PytestYieldFixture {
    pub(crate) fn new() -> Self {
        Self(info(
            "pytest-yield-fixture",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a fixture is declared with `pytest.yield_fixture`, an alias that pytest deprecated and removed",
        ))
    }
}

impl Default for PytestYieldFixture {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PytestYieldFixture {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ATTRIBUTE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for attr in cx.nodes_of(ATTRIBUTE_EXPR) {
            let Some(name) = attr.child_token(IDENT).filter(|t| t.text() == b"yield_fixture") else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if qualified(scopes, attr).as_deref() != Some("pytest.yield_fixture") {
                continue;
            }
            let range = name.text_range();
            let edit = Edit { span: Span::new(range.start, range.end), replacement: "fixture".to_owned() };
            cx.report(attr, "`pytest.yield_fixture` is a removed alias of `pytest.fixture`")
                .fix(Applicability::Safe, "use `pytest.fixture`", vec![edit])
                .emit();
        }
    }
}

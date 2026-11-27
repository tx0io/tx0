use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::calls::{callee_path, keyword};
use crate::scope::Scopes;
use crate::syntax::string_value;

use super::info;

/// Fixtures are made anew for every test unless a wider scope is asked for; writing
/// `scope="function"` repeats the default and makes readers look twice for a difference.
pub(crate) struct DefaultFixtureScope(RuleInfo);

impl DefaultFixtureScope {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-fixture-scope",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a pytest fixture is given `scope=\"function\"`, which is already the default",
        ))
    }
}

impl Default for DefaultFixtureScope {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultFixtureScope {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(scope) = keyword(call, b"scope").filter(|s| s.kind() == STRING_LIT) else { continue };
            if string_value(scope).is_none_or(|v| v.value != b"function") {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if callee_path(scopes, call).as_deref() == Some("pytest.fixture") {
                cx.report(scope, "`scope=\"function\"` is the default scope of a fixture").emit();
            }
        }
    }
}

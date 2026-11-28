use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, IF_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule};

use crate::defs::body;
use crate::pytest::is_test;

use super::info;

/// A test that begins with `if not available: return` counts as passed when the condition
/// holds, and the report does not show that nothing was checked. `pytest.skip(reason)` or
/// `self.skipTest(reason)` make the skip visible.
pub(crate) struct TestPassesByReturning(RuleInfo);

impl TestPassesByReturning {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-passes-by-returning",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a test starts by returning early under a condition, so it passes silently instead of being reported as skipped",
        ))
    }
}

impl Default for TestPassesByReturning {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestPassesByReturning {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::pytest::is_test_module(cx) {
            return;
        }
        if !cx.text().contains("def test") {
            return;
        }
        for def in cx.nodes_of(tx0_python::kind::FUNCTION_DEF) {
            if !is_test(def) {
                continue;
            }
            let Some(first) = body(def).into_iter().next().filter(|s| s.kind() == IF_STMT) else { continue };
            let Some(block) = first.child(BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            if let [only] = statements.as_slice()
                && only.kind() == RETURN_STMT
                && only.first_child().is_none()
                && first.children().count() == 2
            {
                let condition = first.first_child().unwrap_or(first);
                cx.report(
                    condition,
                    "this early `return` makes the test pass without checking anything; skip it instead",
                )
                .emit();
            }
        }
    }
}

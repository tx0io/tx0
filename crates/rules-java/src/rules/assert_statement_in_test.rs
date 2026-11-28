use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::ASSERT_STMT;

use super::test_code::test_methods;

/// `assert` statements are skipped when assertions are disabled, as they are by default
/// outside some build tools. The test framework's assertions always run and report the
/// values that differ.
///
/// Reported is an `assert` statement in a test method.
pub(crate) struct AssertStatementInTest(RuleInfo);

impl AssertStatementInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-keyword-in-test",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a test checks with the `assert` statement, which does nothing unless the JVM runs with assertions enabled",
        ))
    }
}

impl Default for AssertStatementInTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertStatementInTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in test_methods(cx) {
            found.extend(method.descendants().filter(|d| d.kind() == ASSERT_STMT));
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(cx, keyword, "this check runs only with assertions enabled");
        }
    }
}

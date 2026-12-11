use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::imports;

/// The assertions of `JUnit`, `AssertJ` and Hamcrest belong to tests: in production code they
/// add a test library to the runtime class path and throw `AssertionError`, which callers
/// do not expect, where an exception of the application would say what went wrong.
///
/// Reported is an import of `org.junit`, `org.assertj` or `org.hamcrest` assertions in a
/// file whose path has no directory or name that marks it as test code, and that holds no
/// `@Test` method: a test class kept outside the test directory is still a test.
pub(crate) struct TestAssertionInProduction(RuleInfo);

impl TestAssertionInProduction {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-library-in-main-code",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "code outside the tests imports the assertions of a test library",
        ))
    }
}

impl Default for TestAssertionInProduction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestAssertionInProduction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path().to_ascii_lowercase();
        if path.contains("test")
            || path.contains("mock")
            || path.contains("fixture")
            || path.contains("bench")
            || cx.text_has("@Test")
        {
            return;
        }
        let mut found = Vec::new();
        for import in imports(cx) {
            let assertions = import.path.starts_with("org.junit.Assert")
                || import.path.starts_with("org.junit.jupiter.api.Assertions")
                || import.path.starts_with("org.assertj.core.api.Assertions")
                || import.path.starts_with("org.hamcrest.MatcherAssert");
            if assertions {
                found.push(import.node);
            }
        }
        for node in found {
            cx.report(node, "test assertions are imported into code outside the tests").emit();
        }
    }
}

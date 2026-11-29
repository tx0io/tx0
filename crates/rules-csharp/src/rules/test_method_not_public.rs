use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, PUBLIC_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, is_test_method, name_text};

use super::info;

/// xUnit, `NUnit` and `MSTest` discover only public test methods; a private or internal method
/// with `[Fact]`, `[Test]` or `[TestMethod]` compiles and is silently skipped, so whatever it
/// checks is never checked.
pub(crate) struct TestMethodNotPublic(RuleInfo);

impl TestMethodNotPublic {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-method-not-public",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method marked as a test is not public, so the test framework does not run it",
        ))
    }
}

impl Default for TestMethodNotPublic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestMethodNotPublic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Fact", "Test", "Theory"]) {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            if is_test_method(method) && !has_modifier(method, PUBLIC_KW) {
                let name = name_text(method);
                cx.report(
                    method.child(NAME).unwrap_or(method),
                    format!("the test `{name}` is not public and never runs"),
                )
                .emit();
            }
        }
    }
}

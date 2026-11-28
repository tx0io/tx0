use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::METHOD_DECL;

use super::facts::annotations_named;

/// In `JUnit` 5, `@ParameterizedTest`, `@RepeatedTest`, `@TestFactory` and `@TestTemplate`
/// each make a method a test of their own kind. Adding `@Test` as well registers the method
/// twice, and the plain run without arguments fails, as the `JUnit` user guide explains.
///
/// Reported is a method annotated with `@Test` and one of these.
pub(crate) struct CompetingTestAnnotations(RuleInfo);

impl CompetingTestAnnotations {
    pub(crate) fn new() -> Self {
        Self(info(
            "competing-test-annotations",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a test method carries @Test together with another annotation that makes it a test",
        ))
    }
}

impl Default for CompetingTestAnnotations {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompetingTestAnnotations {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let test = annotations_named(method, &["Test"]);
            if !test.is_empty()
                && !annotations_named(
                    method,
                    &["ParameterizedTest", "RepeatedTest", "TestFactory", "TestTemplate"],
                )
                .is_empty()
            {
                found.push((test[0], "`@Test` and another test annotation make this method run twice"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{METHOD_DECL, PRIVATE_KW, STATIC_KW};

use super::facts::annotations_named;
use crate::decl;
use crate::scope::Scopes;

/// `JUnit` Jupiter runs only test methods that are not `private`, not `static` and return
/// `void`, as its user guide says; others are skipped without a word, so the test looks
/// green while it never ran.
///
/// Reported, in a file that imports `org.junit.jupiter`, is a method annotated `@Test`,
/// `@ParameterizedTest` or `@RepeatedTest` that is private or static or does not return
/// `void`.
pub(crate) struct SkippedJunitTest(RuleInfo);

impl SkippedJunitTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "skipped-junit-test",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a JUnit 5 test method is private, static or returns a value, so JUnit silently skips it",
        ))
    }
}

impl Default for SkippedJunitTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SkippedJunitTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !scopes.imports().iter().any(|i| i.path.starts_with("org.junit.jupiter")) {
            return;
        }
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let tests = annotations_named(method, &["Test", "ParameterizedTest", "RepeatedTest"]);
            let Some(test) = tests.first() else { continue };
            let why = if decl::has_modifier(method, PRIVATE_KW) {
                "private"
            } else if decl::has_modifier(method, STATIC_KW) {
                "static"
            } else if !decl::returns_void(method) {
                "not `void`"
            } else {
                continue;
            };
            found.push((*test, format!("JUnit skips this test silently, since it is {why}")));
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

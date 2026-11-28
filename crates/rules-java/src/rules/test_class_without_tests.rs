use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, EXTENDS_CLAUSE, NAME, SOURCE_FILE};

use super::test_code::{imports_from, is_test_method};
use crate::decl;

/// A class called `ParserTest` is expected to hold tests. Without a single test method,
/// either its tests were deleted and the class left behind, or their annotation is
/// missing and they never run.
///
/// Reported is a top-level class, neither abstract nor extending another class, whose name
/// ends in `Test` or `Tests`, in a file that imports `JUnit` or `TestNG`, that has no method
/// marked as a test, no `@Nested` class and no class-level `@Test`.
pub(crate) struct TestClassWithoutTests(RuleInfo);

impl TestClassWithoutTests {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-class-without-tests",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class named like a test class declares no test, so the test runner finds nothing in it",
        ))
    }
}

impl Default for TestClassWithoutTests {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestClassWithoutTests {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "org.junit") && !imports_from(cx, "org.testng") {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if class.parent().is_none_or(|p| p.kind() != SOURCE_FILE)
                || decl::has_modifier(class, ABSTRACT_KW)
                || class.child(EXTENDS_CLAUSE).is_some()
            {
                continue;
            }
            let Some(name) = decl::name(class) else { continue };
            if !(name.ends_with(b"Test") || name.ends_with(b"Tests"))
                || decl::annotations(class).next().is_some()
            {
                continue;
            }
            let has_tests = class
                .descendants()
                .any(|d| is_test_method(d) || (d.kind() == CLASS_DECL && decl::annotated(d, "Nested")));
            if !has_tests {
                found.push(class);
            }
        }
        for class in found {
            cx.report(class.child(NAME).unwrap_or(class), "this test class declares no test").emit();
        }
    }
}

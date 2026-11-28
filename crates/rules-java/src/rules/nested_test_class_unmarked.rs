use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL, STATIC_KW};

use super::facts::annotations_named;
use crate::decl;
use crate::scope::Scopes;

/// `JUnit` Jupiter discovers the tests of an inner, non-static class only when it is
/// annotated `@Nested`; without it the class is ignored and its tests never run, while
/// the build stays green.
///
/// Reported, in a file that imports `org.junit.jupiter`, is a non-static member class
/// without `@Nested` that declares a method annotated `@Test`, `@ParameterizedTest` or
/// `@RepeatedTest`.
pub(crate) struct NestedTestClassUnmarked(RuleInfo);

impl NestedTestClassUnmarked {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-test-class-unmarked",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an inner class with JUnit 5 tests lacks @Nested, so its tests never run",
        ))
    }
}

impl Default for NestedTestClassUnmarked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedTestClassUnmarked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !scopes.imports().iter().any(|i| i.path.starts_with("org.junit.jupiter")) {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if decl::owner_type(class).is_none_or(|o| o.kind() != CLASS_DECL)
                || decl::has_modifier(class, STATIC_KW)
                || !annotations_named(class, &["Nested"]).is_empty()
            {
                continue;
            }
            let tests = decl::members(class)
                .filter(|m| m.kind() == METHOD_DECL)
                .any(|m| !annotations_named(m, &["Test", "ParameterizedTest", "RepeatedTest"]).is_empty());
            if tests {
                found.push((
                    class.child(tx0_java::kind::NAME).unwrap_or(class),
                    "the tests of this inner class never run without `@Nested`",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, METHOD_DECL, NAME};

use super::support::calls_named;
use super::test_code::imports_from;
use crate::decl;

/// `JUnit` 3 called `setUp` and `tearDown` by name; `JUnit` 4 and 5 call only methods marked
/// `@Before`, `@BeforeEach`, `@After` or `@AfterEach`. Without the annotation, the
/// preparation silently never runs.
///
/// Reported is `setUp` or `tearDown` without parameters and without annotations in a class
/// without an `extends` clause, in a file that imports `org.junit` and that never calls the
/// method itself.
pub(crate) struct UnannotatedSetup(RuleInfo);

impl UnannotatedSetup {
    pub(crate) fn new() -> Self {
        Self(info(
            "unannotated-setup",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a JUnit 4 or 5 test class has a `setUp` or `tearDown` method without the annotation that would make the framework call it",
        ))
    }
}

impl Default for UnannotatedSetup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnannotatedSetup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "org.junit") {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if class.child(EXTENDS_CLAUSE).is_some() {
                continue;
            }
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                let Some(name) = decl::name(method).filter(|n| *n == b"setUp" || *n == b"tearDown") else {
                    continue;
                };
                if !decl::parameters(method).is_empty() || decl::annotations(method).next().is_some() {
                    continue;
                }
                let called =
                    !calls_named(cx, &[if name == b"setUp" { "setUp" } else { "tearDown" }]).is_empty();
                if !called {
                    found.push(method);
                }
            }
        }
        for method in found {
            cx.report(
                method.child(NAME).unwrap_or(method),
                "without an annotation, JUnit never calls this method",
            )
            .emit();
        }
    }
}

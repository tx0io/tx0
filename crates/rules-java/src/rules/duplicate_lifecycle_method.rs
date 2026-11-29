use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL};

use super::facts::annotations_named;
use crate::decl;

/// `JUnit` runs all methods annotated `@BeforeEach`, or `@Before` in `JUnit` 4, but in an
/// order it does not define. With two of them, a setup that depends on the other works or
/// fails depending on the JVM and the method names.
///
/// Reported is the second method of a class with the same one of `@BeforeEach`,
/// `@AfterEach`, `@BeforeAll`, `@AfterAll`, `@Before`, `@After`, `@BeforeClass` and
/// `@AfterClass`.
pub(crate) struct DuplicateLifecycleMethod(RuleInfo);

impl DuplicateLifecycleMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-lifecycle-method",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a test class has two setup or teardown methods of the same kind, which run in no fixed order",
        ))
    }
}

impl Default for DuplicateLifecycleMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateLifecycleMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            for kind in LIFECYCLE {
                let marked: Vec<_> = decl::members(class)
                    .filter(|m| m.kind() == METHOD_DECL)
                    .filter_map(|m| annotations_named(m, &[kind]).into_iter().next())
                    .collect();
                for annotation in marked.iter().skip(1) {
                    found.push((
                        *annotation,
                        format!("a second `@{kind}` method; JUnit runs them in no fixed order"),
                    ));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

const LIFECYCLE: [&str; 8] =
    ["BeforeEach", "AfterEach", "BeforeAll", "AfterAll", "Before", "After", "BeforeClass", "AfterClass"];

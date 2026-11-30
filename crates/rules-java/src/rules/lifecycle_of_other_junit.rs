use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ANNOTATION, CLASS_DECL, QUALIFIED_NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl;
use crate::scope::Scopes;

/// `JUnit` 4 and `JUnit` 5 run different annotations. A class whose tests use `JUnit` 5's
/// `@Test` runs on the `JUnit` 5 engine, which ignores `JUnit` 4's `@Before`, `@After`,
/// `@BeforeClass`, `@AfterClass` and `@Rule`; a class whose tests use `JUnit` 4's `@Test`
/// runs on `JUnit` 4, which ignores `@BeforeEach`, `@AfterEach`, `@BeforeAll` and
/// `@AfterAll`. The setup then never runs, so tests work on state nobody prepared or leave
/// behind what nobody cleans up, and often still pass.
///
/// Reported is a setup, teardown or rule annotation of one `JUnit` version on a member of a
/// class whose own tests all use the other version. Rules are left alone in a class with
/// `JUnit` 5's rule migration support or with an extension of its own, which may run them.
pub(crate) struct LifecycleOfOtherJunit(RuleInfo);

impl LifecycleOfOtherJunit {
    pub(crate) fn new() -> Self {
        Self(info(
            "lifecycle-of-other-junit",
            Tier::Recommended,
            Level::Error,
            &["bug", "test"],
            "a setup, teardown or rule annotation of one JUnit version sits in a class whose tests run on the other, so it never runs",
        ))
    }
}

impl Default for LifecycleOfOtherJunit {
    fn default() -> Self {
        Self::new()
    }
}

const JUPITER: &str = "org.junit.jupiter.api";
const VINTAGE: &str = "org.junit";

const VINTAGE_LIFECYCLE: [&str; 6] = ["Before", "After", "BeforeClass", "AfterClass", "Rule", "ClassRule"];
const JUPITER_LIFECYCLE: [&str; 4] = ["BeforeEach", "AfterEach", "BeforeAll", "AfterAll"];
const JUPITER_TESTS: [&str; 4] = ["Test", "RepeatedTest", "TestFactory", "TestTemplate"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Version {
    Four,
    Five,
}

impl Rule for LifecycleOfOtherJunit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ANNOTATION]).text(&["org.junit"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.junit") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let mut version = None;
            let mut mixed = false;
            for member in decl::members(class) {
                for annotation in own_annotations(member) {
                    let four = is(&scopes, annotation, VINTAGE, "Test");
                    let five = JUPITER_TESTS.iter().any(|t| is(&scopes, annotation, JUPITER, t))
                        || is(&scopes, annotation, "org.junit.jupiter.params", "ParameterizedTest");
                    // Both on-demand imports leave the simple name ambiguous.
                    mixed |= four && five;
                    let tests = if four {
                        Some(Version::Four)
                    } else if five {
                        Some(Version::Five)
                    } else {
                        None
                    };
                    if let Some(v) = tests {
                        mixed |= version.is_some_and(|known| known != v);
                        version = Some(v);
                    }
                }
            }
            let (Some(version), false) = (version, mixed) else { continue };
            let migration = decl::annotations(class).any(|a| {
                a == b"EnableRuleMigrationSupport"
                    || a == b"EnableJUnit4MigrationSupport"
                    || a == b"ExtendWith"
            });
            for member in decl::members(class) {
                for annotation in own_annotations(member) {
                    let other = match version {
                        Version::Five => VINTAGE_LIFECYCLE.iter().find(|n| {
                            is(&scopes, annotation, VINTAGE, n) && !(migration && n.ends_with("Rule"))
                        }),
                        Version::Four => {
                            JUPITER_LIFECYCLE.iter().find(|n| is(&scopes, annotation, JUPITER, n))
                        }
                    };
                    if let Some(name) = other {
                        found.push((annotation, *name, version));
                    }
                }
            }
        }
        for (annotation, name, version) in found {
            let (this, tests) = match version {
                Version::Five => ("JUnit 4", "JUnit 5"),
                Version::Four => ("JUnit 5", "JUnit 4"),
            };
            cx.report(
                annotation,
                format!(
                    "`@{name}` is from {this}, but the tests of this class run on {tests}, which ignores it"
                ),
            )
            .emit();
        }
    }
}

/// The annotations among the modifiers of a declaration.
fn own_annotations(member: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    member
        .child(tx0_java::kind::MODIFIERS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|a| a.kind() == ANNOTATION)
}

/// Whether an annotation is the type `package.simple`, written by its simple name with an
/// import, or by its qualified name.
fn is(scopes: &Scopes<'_>, annotation: SyntaxNode<'_>, package: &str, simple: &str) -> bool {
    let Some(name) = annotation.child(QUALIFIED_NAME) else { return false };
    let text: Vec<u8> = name.tokens().flat_map(|t| t.text().iter().copied()).collect();
    if text.contains(&b'.') {
        return text == format!("{package}.{simple}").as_bytes();
    }
    text == simple.as_bytes() && scopes.type_is(&text, &format!("{package}.{simple}"))
}

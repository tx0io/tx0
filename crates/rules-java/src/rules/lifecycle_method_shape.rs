use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, METHOD_DECL, PUBLIC_KW, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_means, annotation_simple_name, annotations_named};
use super::info;
use crate::decl;
use crate::scope::Scopes;

/// `JUnit` checks the shape of setup and teardown methods and refuses a class whose methods
/// do not fit, so its tests do not run. `JUnit` 5 requires lifecycle methods to return `void`,
/// and `@BeforeEach` and `@AfterEach` methods not to be `static`. `JUnit` 4 requires
/// `@BeforeClass` and `@AfterClass` methods to be `public static void`, and `@Before`,
/// `@After` and `@Test` methods to be `public void` and not `static`.
///
/// Reported is a method whose `JUnit` lifecycle annotation, or `JUnit` 4 `@Test`, resolved
/// through the imports, asks for a shape the method does not have. Whether `JUnit` 5's
/// `@BeforeAll` must be `static` depends on a lifecycle that composed annotations and
/// `junit-platform.properties` can set, so the rule does not judge it.
pub(crate) struct LifecycleMethodShape(RuleInfo);

impl LifecycleMethodShape {
    pub(crate) fn new() -> Self {
        Self(info(
            "lifecycle-method-shape",
            Tier::Recommended,
            Level::Error,
            &["bug", "test"],
            "a JUnit setup, teardown or JUnit 4 test method has a modifier or return type that JUnit rejects, so the class fails to run",
        ))
    }
}

impl Default for LifecycleMethodShape {
    fn default() -> Self {
        Self::new()
    }
}

const JUPITER_CLASS_LEVEL: [&str; 2] = ["org.junit.jupiter.api.BeforeAll", "org.junit.jupiter.api.AfterAll"];
const JUPITER_METHOD_LEVEL: [&str; 2] =
    ["org.junit.jupiter.api.BeforeEach", "org.junit.jupiter.api.AfterEach"];
const VINTAGE_CLASS_LEVEL: [&str; 2] = ["org.junit.BeforeClass", "org.junit.AfterClass"];
const VINTAGE_METHOD_LEVEL: [&str; 3] = ["org.junit.Before", "org.junit.After", "org.junit.Test"];

impl Rule for LifecycleMethodShape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL]).text(&["org.junit"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.junit") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                let is_static = decl::has_modifier(method, STATIC_KW);
                let is_public = decl::has_modifier(method, PUBLIC_KW);
                for annotation in annotations_named(method, &ALL_NAMES) {
                    let means = |names: &[&str]| annotation_means(&scopes, annotation, names);
                    let returns_value = !decl::returns_void(method);
                    let why = if means(&JUPITER_CLASS_LEVEL) {
                        returns_value.then_some("JUnit 5 requires this method to return `void`")
                    } else if means(&JUPITER_METHOD_LEVEL) {
                        if is_static {
                            Some("JUnit 5 requires this method not to be `static`")
                        } else if returns_value {
                            Some("JUnit 5 requires this method to return `void`")
                        } else {
                            None
                        }
                    } else if means(&VINTAGE_CLASS_LEVEL) {
                        if !is_static || !is_public {
                            Some("JUnit 4 requires this method to be `public static`")
                        } else if returns_value {
                            Some("JUnit 4 requires this method to return `void`")
                        } else {
                            None
                        }
                    } else if means(&VINTAGE_METHOD_LEVEL) {
                        if is_static {
                            Some("JUnit 4 requires this method not to be `static`")
                        } else if !is_public {
                            Some("JUnit 4 requires this method to be `public`")
                        } else if returns_value {
                            Some("JUnit 4 requires this method to return `void`")
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(why) = why {
                        found.push((annotation, why));
                        break;
                    }
                }
            }
        }
        for (annotation, why) in found {
            let name = annotation_simple_name(annotation).map(String::from_utf8_lossy).unwrap_or_default();
            cx.report(annotation, format!("{why}; with this `@{name}` the class fails before its tests run"))
                .emit();
        }
    }
}

const ALL_NAMES: [&str; 9] = [
    "BeforeAll",
    "AfterAll",
    "BeforeEach",
    "AfterEach",
    "BeforeClass",
    "AfterClass",
    "Before",
    "After",
    "Test",
];

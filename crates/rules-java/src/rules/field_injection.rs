use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, FIELD_DECL, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_simple_name, annotations_named};
use super::info;
use crate::decl;

/// A dependency injected into a field with `@Autowired` or `@Inject` is invisible in the
/// class's constructor: the class can be created without it, a unit test has to use
/// reflection or start a container to set it, the field cannot be `final`, and a cycle
/// between beans goes unnoticed until run time. Constructor injection states the
/// dependencies, lets the fields be final and makes the class usable with `new`, which is
/// what the Spring documentation recommends for mandatory dependencies.
///
/// Reported is an instance field annotated `@Autowired` or `@Inject` outside test code, in
/// a file that imports Spring or `javax.inject` or `jakarta.inject`. Test classes, where
/// the test framework injects fields, are left alone.
pub(crate) struct FieldInjection(RuleInfo);

impl FieldInjection {
    pub(crate) fn new() -> Self {
        Self(info(
            "field-injection",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a dependency is injected into a field instead of the constructor, which hides it and needs a container to build the class",
        ))
    }
}

impl Default for FieldInjection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FieldInjection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL]).tokens(&["Autowired", "Inject"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file()
            || !["org.springframework", "javax.inject", "jakarta.inject"]
                .iter()
                .any(|p| super::support::imports_from(cx, p))
        {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if test_class(class) {
                continue;
            }
            for field in decl::members(class).filter(|m| m.kind() == FIELD_DECL) {
                if decl::has_modifier(field, STATIC_KW) {
                    continue;
                }
                if let Some(annotation) =
                    annotations_named(field, &["Autowired", "Inject"]).into_iter().next()
                {
                    found.push(annotation);
                }
            }
        }
        for annotation in found {
            let name = annotation_simple_name(annotation).map(String::from_utf8_lossy).unwrap_or_default();
            cx.report(annotation, format!("this dependency is injected into a field with `@{name}`; a constructor parameter would state it"))
                .emit();
        }
    }
}

/// Whether a class is a test: it has test methods, or a test annotation such as
/// `@SpringBootTest`, or a name that ends in `Test`, `Tests` or `IT`.
fn test_class(class: tx0_syntax::SyntaxNode<'_>) -> bool {
    let name = decl::name(class).unwrap_or_default();
    name.ends_with(b"Test")
        || name.ends_with(b"Tests")
        || name.ends_with(b"IT")
        || decl::annotations(class).any(|a| a.ends_with(b"Test") || a == b"ExtendWith" || a == b"RunWith")
        || decl::members(class).any(super::test_code::is_test_method)
}

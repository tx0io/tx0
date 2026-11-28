use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, DECLARATOR, FIELD_DECL};

use crate::decl;
use crate::syntax::{Call, unparen};

/// With the Mockito extension or runner, `@Mock` fields are created, reset and checked for
/// unused stubs per test. A field set to `mock(X.class)` gets none of that.
///
/// Reported is a field initialized with `mock` in a class annotated with the Mockito
/// extension or runner.
pub(crate) struct MockFieldWithoutAnnotation(RuleInfo);

impl MockFieldWithoutAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "mock-field-without-annotation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a test class run with the Mockito extension or runner creates a mock field with `mock(...)` where `@Mock` would",
        ))
    }
}

impl Default for MockFieldWithoutAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MockFieldWithoutAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(modifiers) = class.child(tx0_java::kind::MODIFIERS) else { continue };
            let mockito =
                modifiers.text().windows(15).any(|w| w == b"MockitoExtensio" || w == b"MockitoJUnitRun");
            if !mockito {
                continue;
            }
            for field in decl::members(class).filter(|m| m.kind() == FIELD_DECL) {
                for declarator in field.children().filter(|d| d.kind() == DECLARATOR) {
                    let mocked = super::support::initializer(declarator)
                        .map(unparen)
                        .and_then(Call::of)
                        .is_some_and(|c| c.named("mock"));
                    if mocked {
                        found.push(declarator);
                    }
                }
            }
        }
        for declarator in found {
            cx.report(declarator, "`@Mock` would create and reset this mock per test").emit();
        }
    }
}

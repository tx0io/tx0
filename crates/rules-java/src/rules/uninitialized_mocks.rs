use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, FIELD_DECL, SOURCE_FILE};

use super::support::calls_named;
use crate::decl;

/// `@Mock`, `@Spy`, `@Captor` and `@InjectMocks` only take effect when something processes
/// them: `MockitoAnnotations.openMocks`, the Mockito runner or extension, or the Mockito
/// rule. Without one, the fields are null and the test fails with a
/// `NullPointerException` that points away from the cause.
///
/// Reported is the first such field of a top-level class without an `extends` clause and
/// without class annotations, when the file has no call of `openMocks` or `initMocks` and
/// no Mockito rule.
pub(crate) struct UninitializedMocks(RuleInfo);

impl UninitializedMocks {
    pub(crate) fn new() -> Self {
        Self(info(
            "uninitialized-mocks",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a test class marks fields with Mockito annotations but nothing initializes them, so they stay null",
        ))
    }
}

impl Default for UninitializedMocks {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UninitializedMocks {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@Mock")
            && !cx.text().contains("@Spy")
            && !cx.text().contains("@InjectMocks")
            && !cx.text().contains("@Captor")
        {
            return;
        }
        if !calls_named(cx, &["openMocks", "initMocks", "rule"]).is_empty() {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if class.parent().is_none_or(|p| p.kind() != SOURCE_FILE)
                || class.child(EXTENDS_CLAUSE).is_some()
                || decl::annotations(class).next().is_some()
            {
                continue;
            }
            let field = decl::members(class).find(|m| {
                m.kind() == FIELD_DECL
                    && ["Mock", "Spy", "Captor", "InjectMocks"].iter().any(|a| decl::annotated(*m, a))
            });
            if let Some(field) = field {
                found.push(
                    field
                        .children()
                        .find(|d| d.kind() == tx0_java::kind::DECLARATOR)
                        .and_then(|d| d.child(tx0_java::kind::NAME))
                        .unwrap_or(field),
                );
            }
        }
        for field in found {
            cx.report(field, "nothing initializes the Mockito fields of this class").emit();
        }
    }
}

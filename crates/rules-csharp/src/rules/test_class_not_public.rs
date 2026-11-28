use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, NAME, PUBLIC_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_attribute, has_modifier, name_text};

use super::info;

/// `MSTest` looks for test classes among public types only. A `[TestClass]` that is internal,
/// or private when nested, compiles and none of its tests are run.
pub(crate) struct TestClassNotPublic(RuleInfo);

impl TestClassNotPublic {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-class-not-public",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an MSTest `[TestClass]` is not public, so none of its tests run",
        ))
    }
}

impl Default for TestClassNotPublic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestClassNotPublic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["TestClass"]) {
            return;
        }
        for class in cx.nodes_of(CLASS_DECL) {
            if has_attribute(class, "TestClass") && !has_modifier(class, PUBLIC_KW) {
                let name = name_text(class);
                cx.report(
                    class.child(NAME).unwrap_or(class),
                    format!("the test class `{name}` is not public and none of its tests run"),
                )
                .emit();
            }
        }
    }
}

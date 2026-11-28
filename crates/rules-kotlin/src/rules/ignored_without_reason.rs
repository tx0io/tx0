use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A disabled test without a reason stays disabled: nobody knows when it may come back. A
/// short reason in the annotation, or a link to an issue, tells the next reader.
pub(crate) struct IgnoredWithoutReason(RuleInfo);

impl IgnoredWithoutReason {
    pub(crate) fn new() -> Self {
        Self(info(
            "disabled-test-without-reason",
            Tier::Strict,
            Level::Warning,
            &["test", "maintainability"],
            "a test is disabled with `@Ignore` or `@Disabled` without saying why",
        ))
    }
}

impl Default for IgnoredWithoutReason {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredWithoutReason {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for annotation in cx.nodes_of(ANNOTATION) {
            let Some(ty) = annotation.child(USER_TYPE) else { continue };
            if !matches!(type_name(ty), Some("Ignore" | "Disabled")) {
                continue;
            }
            if annotation.child(ARG_LIST).is_some_and(|l| l.children().next().is_some()) {
                continue;
            }
            cx.report(annotation, "the test is disabled without a reason").emit();
        }
    }
}

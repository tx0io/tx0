use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ANNOTATION, ANNOTATION_ARGS};

/// A disabled test stays disabled until someone knows why it was switched off. The value of
/// `@Disabled` or `@Ignore` keeps the reason next to it and shows up in test reports.
///
/// Reported is `@Disabled` or `@Ignore` without arguments.
pub(crate) struct DisabledTestWithoutReason(RuleInfo);

impl DisabledTestWithoutReason {
    pub(crate) fn new() -> Self {
        Self(info(
            "disabled-test-without-reason",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a test is switched off with `@Disabled` or `@Ignore` without a reason",
        ))
    }
}

impl Default for DisabledTestWithoutReason {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DisabledTestWithoutReason {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            let name = super::facts::annotation_simple_name(annotation);
            if matches!(name, Some(b"Disabled" | b"Ignore"))
                && annotation.child(ANNOTATION_ARGS).is_none_or(|a| a.first_child().is_none())
            {
                found.push(annotation);
            }
        }
        for annotation in found {
            cx.report(annotation, "this test is switched off without a reason").emit();
        }
    }
}

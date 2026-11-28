use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, ATTRIBUTE_ARGS, NAMED_TYPE};
use tx0_rule::{Context, Rule};

use crate::syntax::string_value;

use super::info;

/// A skipped test is a known gap. Without a reason, nobody can tell later whether it is
/// still needed, or what has to happen before it runs again. The rule reports `[Ignore]`
/// without a message and `Skip = ""`.
pub(crate) struct SkippedTestWithoutReason(RuleInfo);

impl SkippedTestWithoutReason {
    pub(crate) fn new() -> Self {
        Self(info(
            "skipped-test-without-reason",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a test is skipped or ignored without a reason",
        ))
    }
}

impl Default for SkippedTestWithoutReason {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SkippedTestWithoutReason {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Ignore", "Skip"]) {
            return;
        }
        for attr in cx.nodes_of(ATTRIBUTE) {
            let Some(name) = attr.child(NAMED_TYPE) else { continue };
            let args = attr.child(ATTRIBUTE_ARGS);
            let bare_ignore = name.text() == b"Ignore" && args.is_none_or(|a| a.children().next().is_none());
            let empty_skip = args.is_some_and(|a| {
                a.children().any(|arg| {
                    arg.text().starts_with(b"Skip")
                        && arg.children().last().and_then(string_value).is_some_and(|s| s.trim().is_empty())
                })
            });
            if bare_ignore || empty_skip {
                cx.report(attr, "the test is skipped without a reason").emit();
            }
        }
    }
}

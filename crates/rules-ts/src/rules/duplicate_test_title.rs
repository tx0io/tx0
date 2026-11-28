use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};
use crate::syntax::string_constant;

/// Test reports and filters identify tests by their titles. Two tests with the same title
/// in one suite cannot be told apart in a report or run on their own, and the second one
/// is often a copy whose title was not updated.
///
/// Reported are tests and suites with a literal title equal to that of an earlier sibling
/// in the same suite or at the top level of the file, unless they are tables.
pub(crate) struct DuplicateTestTitle(RuleInfo);

impl DuplicateTestTitle {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-test-title",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "two tests of the same suite have the same title",
        ))
    }
}

impl Default for DuplicateTestTitle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateTestTitle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = testing::test_calls(cx);
        let mut seen: Vec<(Option<tx0_syntax::NodeId>, testing::Role, String)> = Vec::new();
        for found in &calls {
            if found.has("each") || found.table.is_some() || found.role == testing::Role::Hook {
                continue;
            }
            let Some(title) = found.title().and_then(string_constant) else { continue };
            let parent = testing::owner(found.call).map(|(c, _)| c.call.id());
            let key = (parent, found.role, title);
            if seen.contains(&key) {
                let what = if found.role == testing::Role::Suite { "suite" } else { "test" };
                cx.report(
                    found.title().unwrap_or(found.call),
                    format!("another {what} in this suite has the same title"),
                )
                .emit();
            } else {
                seen.push(key);
            }
        }
    }
}

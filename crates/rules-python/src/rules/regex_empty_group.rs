use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::{Finding, patterns, read};

use super::info;

/// `()` and `(?:)` in a pattern match the empty string and capture nothing useful; they are
/// usually left over from an edit that removed what the group held. Checked are string
/// literals passed as the pattern to the functions of the `re` module.
pub(crate) struct RegexEmptyGroup(RuleInfo);

impl RegexEmptyGroup {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-empty-group",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a pattern has parentheses with nothing between them",
        ))
    }
}

impl Default for RegexEmptyGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexEmptyGroup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            for finding in read(&pattern.value) {
                let message = match finding {
                    Finding::EmptyGroup => "this pattern contains an empty group".to_owned(),
                    _ => continue,
                };
                cx.report(pattern.literal, message).emit();
            }
        }
    }
}

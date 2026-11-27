use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::{Finding, patterns, read};

use super::info;

/// `[A-z]` looks like "all letters", but the range runs from `A` to `z` in code points and
/// takes in the six characters between `Z` and `a`: `[`, `\`, `]`, `^`, `_` and the
/// backtick. `[A-Za-z]` is what was meant.
pub(crate) struct RegexCaseRangeGap(RuleInfo);

impl RegexCaseRangeGap {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-case-range-gap",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a character class of a regular expression has the range `A-z`, which also takes in six punctuation characters",
        ))
    }
}

impl Default for RegexCaseRangeGap {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexCaseRangeGap {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            for finding in read(&pattern.value) {
                let message = match finding {
                    Finding::CaseRangeGap(range) => format!(
                        "the range `{range}` also matches `[`, `]`, `^`, `_` and other punctuation; `A-Za-z` covers the letters"
                    ),
                    _ => continue,
                };
                cx.report(pattern.literal, message).emit();
            }
        }
    }
}

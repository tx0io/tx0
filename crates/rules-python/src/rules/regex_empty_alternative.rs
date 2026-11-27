use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::{Finding, patterns, read};

use super::info;

/// `a||b` and a pattern that starts or ends with `|` have an empty alternative, which matches
/// the empty string everywhere: `re.search("x|", s)` finds a match in every string. Groups
/// such as `(a|)`, a common way to write an optional part, are left alone.
pub(crate) struct RegexEmptyAlternative(RuleInfo);

impl RegexEmptyAlternative {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-empty-alternative",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`||` or a `|` at either end of a pattern adds a choice that matches nothing at all",
        ))
    }
}

impl Default for RegexEmptyAlternative {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexEmptyAlternative {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            for finding in read(&pattern.value) {
                let message = match finding {
                    Finding::EmptyAlternative => {
                        "this pattern has an empty alternative, which matches the empty string".to_owned()
                    }
                    _ => continue,
                };
                cx.report(pattern.literal, message).emit();
            }
        }
    }
}

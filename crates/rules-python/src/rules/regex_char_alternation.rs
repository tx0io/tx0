use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::{Finding, patterns, read};

use super::info;

/// `(a|b|c)` tries each alternative in turn, while the character class `[abc]` matches the
/// same in one step and reads more plainly. A group used for capturing keeps its parentheses:
/// `([abc])`.
pub(crate) struct RegexCharAlternation(RuleInfo);

impl RegexCharAlternation {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-char-alternation",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a group of a regular expression chooses between single characters with `|`",
        ))
    }
}

impl Default for RegexCharAlternation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexCharAlternation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            for finding in read(&pattern.value) {
                let message = match finding {
                    Finding::CharAlternation => "this group chooses between single characters; a character class does that in one step".to_owned(),
                    _ => continue,
                };
                cx.report(pattern.literal, message).emit();
            }
        }
    }
}

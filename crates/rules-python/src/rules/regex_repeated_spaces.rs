use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::{Finding, patterns, read};

use super::info;

/// Several spaces in a row are hard to count when reading a pattern; ` {3}` says how many.
/// Often `\s+` or ` +` was meant, since the text being matched rarely has a fixed number of
/// spaces. Patterns in verbose mode, where spaces are ignored, are not read.
pub(crate) struct RegexRepeatedSpaces(RuleInfo);

impl RegexRepeatedSpaces {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-repeated-spaces",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a pattern holds a run of spaces that is hard to count",
        ))
    }
}

impl Default for RegexRepeatedSpaces {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexRepeatedSpaces {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            for finding in read(&pattern.value) {
                let message = match finding {
                    Finding::RepeatedSpaces(n) => {
                        format!("this pattern has {n} spaces in a row; ` {{{n}}}` says how many")
                    }
                    _ => continue,
                };
                cx.report(pattern.literal, message).emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::{Finding, patterns, read};

use super::info;

/// `[a]` matches exactly what `a` matches. Classes are a common way to escape punctuation,
/// as in `[.]`, so only classes of one letter or digit are reported.
pub(crate) struct RegexSingleCharClass(RuleInfo);

impl RegexSingleCharClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-single-char-class",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "brackets in a pattern wrap one letter or digit, which matches the same without them",
        ))
    }
}

impl Default for RegexSingleCharClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexSingleCharClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            for finding in read(&pattern.value) {
                let message = match finding {
                    Finding::SingleCharClass(c) => format!("`[{c}]` matches the same as `{c}`"),
                    _ => continue,
                };
                cx.report(pattern.literal, message).emit();
            }
        }
    }
}

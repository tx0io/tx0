use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::{Finding, patterns, read};

use super::info;

/// `[a-z_a]` lists `a` twice, once in the range and once on its own. The class matches the
/// same either way, so the repetition is harmless in itself, but it often shows that a
/// different character was meant, or that an unescaped `-` made a range where none was
/// intended.
pub(crate) struct RegexDuplicateClassMember(RuleInfo);

impl RegexDuplicateClassMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-duplicate-class-member",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a bracket set in a pattern names the same character twice",
        ))
    }
}

impl Default for RegexDuplicateClassMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexDuplicateClassMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            for finding in read(&pattern.value) {
                let message = match finding {
                    Finding::DuplicateInClass(c) => {
                        format!("the character `{c}` appears twice in a character class")
                    }
                    _ => continue,
                };
                cx.report(pattern.literal, message).emit();
            }
        }
    }
}

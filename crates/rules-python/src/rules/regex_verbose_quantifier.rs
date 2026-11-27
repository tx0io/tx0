use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::{Finding, patterns, read};

use super::info;

/// `{1}` repeats once, which is what an item does on its own; `{0,}`, `{1,}` and `{0,1}` are
/// `*`, `+` and `?` written out.
pub(crate) struct RegexVerboseQuantifier(RuleInfo);

impl RegexVerboseQuantifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-verbose-quantifier",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a quantifier of a regular expression is written in a longer form than needed, or does nothing",
        ))
    }
}

impl Default for RegexVerboseQuantifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexVerboseQuantifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            for finding in read(&pattern.value) {
                let message = match finding {
                    Finding::VerboseQuantifier(text, shorter) => {
                        if shorter == "nothing" {
                            format!("the quantifier `{text}` does nothing")
                        } else {
                            format!("the quantifier `{text}` is `{shorter}` written out")
                        }
                    }
                    _ => continue,
                };
                cx.report(pattern.literal, message).emit();
            }
        }
    }
}

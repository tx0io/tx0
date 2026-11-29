use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;

use super::info;

/// `\1` is a back reference but `\012` is a newline and `\0` a null character; the same
/// backslash-digit form means two things depending on the digits. `\n`, `\x0a` or `\u000a`
/// say the character without the ambiguity.
pub(crate) struct RegexOctalEscape(RuleInfo);

impl RegexOctalEscape {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-octal-escape",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a pattern writes a character as an octal escape such as `\\012`, which reads like a back reference",
        ))
    }
}

impl Default for RegexOctalEscape {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexOctalEscape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("\\0") {
            return;
        }
        for pattern in patterns(cx) {
            let chars: Vec<char> = pattern.value.chars().collect();
            let mut at = 0;
            let mut found = false;
            while at + 1 < chars.len() {
                if chars[at] == '\\' {
                    if chars[at + 1] == '0' {
                        found = true;
                        break;
                    }
                    at += 2;
                } else {
                    at += 1;
                }
            }
            if found {
                cx.report(
                    pattern.literal,
                    "an octal escape looks like a back reference; `\\x` says the code",
                )
                .emit();
            }
        }
    }
}

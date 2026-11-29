use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;

use super::info;

/// A letter written with a combining accent, such as `e` followed by U+0301, is two code points;
/// inside `[...]` they become two separate members, so the class matches a bare `e` or a lone
/// accent rather than the accented letter. The precomposed character, or an alternation, says
/// what was meant.
pub(crate) struct RegexCombiningMarkInClass(RuleInfo);

impl RegexCombiningMarkInClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-combining-mark-in-class",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a character class of a pattern holds a combining mark, which is matched apart from the letter it decorates",
        ))
    }
}

impl Default for RegexCombiningMarkInClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexCombiningMarkInClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            let chars: Vec<char> = pattern.value.chars().collect();
            let mut inside = false;
            let mut at = 0;
            let mut found = false;
            while at < chars.len() {
                match chars[at] {
                    '\\' => at += 1,
                    '[' if !inside => inside = true,
                    ']' if inside => inside = false,
                    c if inside && ('\u{300}'..='\u{36f}').contains(&c) => {
                        found = true;
                        break;
                    }
                    _ => {}
                }
                at += 1;
            }
            if found {
                cx.report(
                    pattern.literal,
                    "a combining mark in a class is matched on its own, not with its letter",
                )
                .emit();
            }
        }
    }
}

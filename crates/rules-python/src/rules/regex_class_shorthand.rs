use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::regex::patterns;

use super::info;

/// `\d`, `\w` and `\s` are shorter and read at a glance; `[0-9]` and `[a-zA-Z0-9_]` make readers
/// check the ranges. In Python 3, `\d` and `\w` also match digits and letters of other scripts
/// unless `re.ASCII` is given. So only patterns where both mean the same are reported: bytes
/// patterns, and patterns with `re.ASCII` or `(?a)`.
pub(crate) struct RegexClassShorthand(RuleInfo);

impl RegexClassShorthand {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-class-shorthand",
            Tier::All,
            Level::Note,
            &["style"],
            "a pattern spells out a character class that has a shorthand, such as `[0-9]` for `\\d`",
        ))
    }
}

impl Default for RegexClassShorthand {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexClassShorthand {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("[0-9]") && !cx.text_has("_]") && !cx.text_has("[^0-9]") {
            return;
        }
        for pattern in patterns(cx) {
            let value = &pattern.value;
            let ascii = pattern.bytes
                || pattern.flags.contains('a')
                || value.match_indices("(?").any(|(at, _)| {
                    value[at + 2..].chars().take_while(char::is_ascii_alphabetic).any(|c| c == 'a')
                });
            if !ascii {
                continue;
            }
            let shorthand = [
                ("[0-9]", "\\d"),
                ("[^0-9]", "\\D"),
                ("[a-zA-Z0-9_]", "\\w"),
                ("[A-Za-z0-9_]", "\\w"),
                ("[_a-zA-Z0-9]", "\\w"),
            ]
            .iter()
            .find(|(class, _)| value.contains(class));
            if let Some((class, short)) = shorthand {
                cx.report(pattern.literal, format!("`{class}` can be written `{short}`")).emit();
            }
        }
    }
}

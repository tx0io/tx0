use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::patterns;

/// Unicode property escapes such as `\p{L}` only work in patterns with the `u` or `v`
/// flag. Without it, `\p` is an escaped `p`, so `/\p{L}+/` matches `p{L}`, `p{LL}` and so
/// on, and never a letter.
///
/// Reported are patterns with `\p{` or `\P{` and flags without `u` and `v`.
pub(crate) struct PropertyEscapeWithoutUnicodeFlag(RuleInfo);

impl PropertyEscapeWithoutUnicodeFlag {
    pub(crate) fn new() -> Self {
        Self(info(
            "property-escape-without-unicode-flag",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a pattern uses `\\p{...}` without the `u` or `v` flag, so it matches the letters `p{...}` instead of a Unicode property",
        ))
    }
}

impl Default for PropertyEscapeWithoutUnicodeFlag {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PropertyEscapeWithoutUnicodeFlag {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let Some(flags) = found.flags.as_deref() else { continue };
            if flags.contains('u') || flags.contains('v') {
                continue;
            }
            let text = &found.text;
            let escaped = text
                .match_indices("\\p{")
                .chain(text.match_indices("\\P{"))
                .any(|(i, _)| text[..i].chars().rev().take_while(|c| *c == '\\').count() % 2 == 0);
            if escaped {
                let node = cx.tree().node(found.node);
                cx.report(
                    node,
                    "without the `u` flag, `\\p{...}` matches literal letters, not a Unicode property",
                )
                .emit();
            }
        }
    }
}

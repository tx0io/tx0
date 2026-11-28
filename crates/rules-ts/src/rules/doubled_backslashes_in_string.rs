use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{LITERAL, STRING};

use super::info;

/// Paths and patterns with backslashes need each one doubled in a normal string, which
/// makes them hard to read and easy to get wrong. `String.raw` keeps them as written.
///
/// Reported are string literals with two or more escaped backslashes and no other
/// escapes.
pub(crate) struct DoubledBackslashesInString(RuleInfo);

impl DoubledBackslashesInString {
    pub(crate) fn new() -> Self {
        Self(info(
            "doubled-backslashes-in-string",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a path or pattern is written with every `\\\\` doubled, which `String.raw` avoids",
        ))
    }
}

impl Default for DoubledBackslashesInString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubledBackslashesInString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("\\\\") {
            return;
        }
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
            let text = crate::syntax::token_str(token);
            let mut doubled = 0;
            let mut other = false;
            let mut chars = text.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    match chars.next() {
                        Some('\\') => doubled += 1,
                        _ => other = true,
                    }
                }
            }
            if doubled >= 2 && !other {
                cx.report(literal, "these doubled backslashes read better in `String.raw`").emit();
            }
        }
    }
}

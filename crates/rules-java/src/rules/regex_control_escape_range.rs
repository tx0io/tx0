use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::sites;
use crate::scope::Scopes;

/// `\cX` stands for the control character whose code is that of `X` with bit 64 flipped.
/// For the letters `@` to `_` that gives the control characters 0 to 31; for a lower case
/// letter such as `\ca` it gives `!`, not Ctrl-A.
///
/// Reported is a regular expression with `\c` followed by a character outside `@` to `_`.
pub(crate) struct RegexControlEscapeRange(RuleInfo);

impl RegexControlEscapeRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-control-escape-range",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a regular expression uses `\\c` with a character outside `@` to `_`, so it matches a different character than the control character meant",
        ))
    }
}

impl Default for RegexControlEscapeRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexControlEscapeRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let bytes = site.source.as_bytes();
            let mut i = 0;
            while i + 2 < bytes.len() + 1 {
                if bytes[i] == b'\\' {
                    if bytes.get(i + 1) == Some(&b'c')
                        && bytes.get(i + 2).is_some_and(|c| !(b'@'..=b'_').contains(c))
                    {
                        found.push(site.node);
                        break;
                    }
                    i += 2;
                    continue;
                }
                i += 1;
            }
        }
        for node in found {
            cx.report(node, "this control escape does not stand for a control character").emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{Kind, parse, patterns, walk};
use crate::syntax::recovered;

/// `/^[]$/`, `new RegExp("a[]b")`: an empty character class matches no character at all,
/// so the part of the pattern around it, and often the whole pattern, can never match.
/// Usually the brackets were meant to be escaped, or characters were left out.
///
/// `[^]`, which matches any character, is not empty and is left alone.
pub(crate) struct RegexNeverMatches(RuleInfo);

impl RegexNeverMatches {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-never-matches",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a pattern contains `[]`, a set that no character fits",
        ))
    }
}

impl Default for RegexNeverMatches {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexNeverMatches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            if flags.contains('v') {
                continue;
            }
            let Some(parsed) = parse(&found.text, flags.contains('u')) else { continue };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let empty = nodes
                .iter()
                .any(|n| matches!(&n.kind, Kind::Class { negated: false, items } if items.is_empty()));
            let node = cx.tree().node(found.node);
            if empty && !recovered(node) {
                cx.report(node, "`[]` in this pattern matches no character, so this part never matches")
                    .emit();
            }
        }
    }
}

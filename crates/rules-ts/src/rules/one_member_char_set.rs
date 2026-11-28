use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{ClassItem, Kind, parse, patterns, walk};

/// A class with one member matches that character, as the character written alone does.
/// Classes are sometimes used to avoid an escape, as `[.]` for a dot, which `\.` says as
/// well.
///
/// Reported are classes in literal patterns with exactly one literal character that is not
/// negated.
pub(crate) struct OneMemberCharSet(RuleInfo);

impl OneMemberCharSet {
    pub(crate) fn new() -> Self {
        Self(info(
            "one-member-char-set",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a character class lists a single character, as `[a]`, which the character alone matches",
        ))
    }
}

impl Default for OneMemberCharSet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OneMemberCharSet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            if !found.literal {
                continue;
            }
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let single = nodes.iter().any(|n| matches!(&n.kind, Kind::Class { negated: false, items } if matches!(items.as_slice(), [ClassItem::Char(c)] if !c.is_whitespace())));
            if single {
                cx.report(cx.tree().node(found.node), "this pattern has a class with a single character")
                    .emit();
            }
        }
    }
}

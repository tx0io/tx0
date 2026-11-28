use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Item, Node, sites, walk};
use crate::scope::Scopes;

/// `[é]` written with a combining accent is a class of two code points, `e` and the
/// accent, and matches either alone. The same holds for emoji joined with U+200D. Such
/// characters belong outside classes, as alternatives.
///
/// Reported is a class that contains a combining mark (U+0300 to U+036F), a variation
/// selector or U+200D.
pub(crate) struct GraphemeInRegexClass(RuleInfo);

impl GraphemeInRegexClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "grapheme-in-regex-class",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a character class of a regular expression contains a combining mark or joiner, so it matches the parts of a character separately, not the character",
        ))
    }
}

impl Default for GraphemeInRegexClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GraphemeInRegexClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let joiner = |c: char| {
            ('\u{300}'..='\u{36f}').contains(&c) || ('\u{fe00}'..='\u{fe0f}').contains(&c) || c == '\u{200d}'
        };
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let mut hit = false;
            walk(root, &mut |node, _| {
                if let Node::Class(_, items, _) = node
                    && items.iter().any(|i| matches!(i, Item::Char(c) if joiner(*c)))
                {
                    hit = true;
                }
            });
            if hit {
                found.push(site.node);
            }
        }
        for node in found {
            cx.report(node, "this class splits a character into its parts").emit();
        }
    }
}

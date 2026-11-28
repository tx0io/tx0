use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::sites;
use crate::scope::Scopes;

/// `é` can be one code point or `e` followed by a combining accent; text from other systems
/// often uses the second form. Without `Pattern.CANON_EQ` a pattern matches only the form
/// it was written in.
///
/// Reported is a pattern given to `Pattern.compile` with a letter from U+00C0 to U+024F
/// and without the `CANON_EQ` flag.
pub(crate) struct RegexWithoutCanonicalEquivalence(RuleInfo);

impl RegexWithoutCanonicalEquivalence {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-without-canonical-equivalence",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a regular expression contains an accented letter but is compiled without `CANON_EQ`, so the same letter written in decomposed form does not match",
        ))
    }
}

impl Default for RegexWithoutCanonicalEquivalence {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexWithoutCanonicalEquivalence {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            if site.method != "compile" || !site.flags_known() || site.has_flag("CANON_EQ", '\0') {
                continue;
            }
            if site.source.chars().any(|c| ('\u{c0}'..='\u{24f}').contains(&c) && c.is_alphabetic()) {
                found.push(site.node);
            }
        }
        for node in found {
            cx.report(node, "decomposed forms of the accented letters here do not match").emit();
        }
    }
}

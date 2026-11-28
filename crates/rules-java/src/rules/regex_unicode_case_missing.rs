use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::sites;
use crate::scope::Scopes;

/// `Pattern.compile("straße", Pattern.CASE_INSENSITIVE)` still tells `ß` from `SS` and `é`
/// from `É`: by itself the flag ignores case for ASCII letters only, as the documentation
/// of `Pattern.CASE_INSENSITIVE` says. `UNICODE_CASE`, or `(?iu)` inside the pattern,
/// extends it to all letters.
///
/// Reported is a pattern that ignores case, by flag or `(?i)`, contains a letter beyond
/// ASCII and does not ask for `UNICODE_CASE`, `(?u)`, `UNICODE_CHARACTER_CLASS` or `(?U)`.
pub(crate) struct RegexUnicodeCaseMissing(RuleInfo);

impl RegexUnicodeCaseMissing {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-unicode-case-missing",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a regular expression ignores case for letters beyond ASCII without the flag that makes it do so",
        ))
    }
}

impl Default for RegexUnicodeCaseMissing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexUnicodeCaseMissing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let _ = root;
            let insensitive = site.has_flag("CASE_INSENSITIVE", 'i');
            let unicode = site.has_flag("UNICODE_CASE", 'u') || site.has_flag("UNICODE_CHARACTER_CLASS", 'U');
            let wide = site.source.chars().any(|c| !c.is_ascii() && c.is_alphabetic());
            if insensitive && !unicode && wide && site.flags_known() {
                found.push((
                    site.node,
                    "case is ignored only for ASCII letters here; `UNICODE_CASE` covers the others"
                        .to_owned(),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

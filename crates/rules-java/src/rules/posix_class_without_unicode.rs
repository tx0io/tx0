use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::sites;
use crate::scope::Scopes;

/// `\p{Alpha}`, `\p{Lower}`, `\p{Upper}`, `\p{Alnum}`, `\p{Punct}` and `\p{Space}` cover
/// ASCII only unless `Pattern.UNICODE_CHARACTER_CLASS` is set: `é` is not `\p{Alpha}`.
/// `\p{L}` and its kin, or the flag, cover every script.
///
/// Reported is a pattern with one of these classes and without the flag or `(?U)`.
pub(crate) struct PosixClassWithoutUnicode(RuleInfo);

impl PosixClassWithoutUnicode {
    pub(crate) fn new() -> Self {
        Self(info(
            "posix-class-without-unicode",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a regular expression uses a POSIX class such as `\\p{Alpha}` without `UNICODE_CHARACTER_CLASS`, so it matches ASCII only",
        ))
    }
}

impl Default for PosixClassWithoutUnicode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PosixClassWithoutUnicode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            if !site.flags_known() || site.has_flag("UNICODE_CHARACTER_CLASS", 'U') {
                continue;
            }
            let posix = [
                "\\p{Alpha}",
                "\\p{Lower}",
                "\\p{Upper}",
                "\\p{Alnum}",
                "\\p{Punct}",
                "\\p{Space}",
                "\\p{Graph}",
                "\\p{Print}",
            ];
            if posix.iter().any(|p| site.source.contains(p)) {
                found.push(site.node);
            }
        }
        for node in found {
            cx.report(node, "this POSIX class matches ASCII only").emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{comments, info};

/// `/// <reference path="./other.ts" />` pulls another file into the compilation behind the
/// back of the module system. An `import` says the same in a way that bundlers, editors and
/// readers follow.
///
/// Reported are `/// <reference path=...>` comments outside declaration files. References
/// to types and libraries, `types=` and `lib=`, and everything in `.d.ts` files, where
/// references are the way to declare dependencies, are left alone.
pub(crate) struct TripleSlashReference(RuleInfo);

impl TripleSlashReference {
    pub(crate) fn new() -> Self {
        Self(info(
            "triple-slash-reference",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `/// <reference path>` comment includes another file instead of an import",
        ))
    }
}

impl Default for TripleSlashReference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TripleSlashReference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with(".d.ts") {
            return;
        }
        for comment in comments::all(cx) {
            let Some(rest) = comment.text.strip_prefix("///") else { continue };
            let rest = rest.trim_start();
            if rest.starts_with("<reference") && rest.contains("path=") {
                cx.report_span(
                    comment.span,
                    crate::symbol(comment.next),
                    "this reference includes a file; import it instead",
                )
                .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `@Deprecated("...", ReplaceWith("newName()"))` lets the IDE rewrite the callers. Without
/// it each caller has to work out the replacement from the message. Deprecations that hide
/// a declaration with `level = DeprecationLevel.HIDDEN` are left out.
pub(crate) struct DeprecatedWithoutReplacement(RuleInfo);

impl DeprecatedWithoutReplacement {
    pub(crate) fn new() -> Self {
        Self(info(
            "deprecated-without-replacement",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`@Deprecated` gives no `ReplaceWith`, so callers are not told what to use instead",
        ))
    }
}

impl Default for DeprecatedWithoutReplacement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedWithoutReplacement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for annotation in cx.nodes_of(ANNOTATION) {
            let Some(ty) = annotation.child(USER_TYPE) else { continue };
            if type_name(ty) != Some("Deprecated") {
                continue;
            }
            let args = annotation.child(ARG_LIST).map_or("", text);
            if args.contains("ReplaceWith") || args.contains("HIDDEN") {
                continue;
            }
            cx.report(annotation, "the deprecation does not say what to use instead")
                .note("add `ReplaceWith(...)`")
                .emit();
        }
    }
}

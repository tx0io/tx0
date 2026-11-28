use crate::syntax::{calls_named, is_string_literal, unparen, uses_namespace};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The string form of `Include` names a navigation property in a string, which breaks
/// silently when the property is renamed. The lambda form, `Include(o => o.Lines)`, is
/// checked by the compiler and followed by refactorings.
pub(crate) struct IncludeByString(RuleInfo);

impl IncludeByString {
    pub(crate) fn new() -> Self {
        Self(info(
            "include-by-string",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a navigation is loaded with `Include(\"Name\")`, which the compiler cannot check",
        ))
    }
}

impl Default for IncludeByString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncludeByString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Include("]) {
            return;
        }
        if !uses_namespace(cx, "Microsoft.EntityFrameworkCore") && !uses_namespace(cx, "System.Data.Entity") {
            return;
        }
        for call in calls_named(cx, &["Include", "ThenInclude"]) {
            if call.receiver.is_some()
                && call.arg_count() == 1
                && call.arguments().next().is_some_and(|a| is_string_literal(unparen(a)))
            {
                cx.report(call.node, "the navigation is named in a string")
                    .note("use the lambda form of `Include`")
                    .emit();
            }
        }
    }
}

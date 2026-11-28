use crate::syntax::{calls_named, uses_namespace};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The header dictionary of ASP.NET Core throws `ArgumentException` from `Add` when the
/// header exists, which happens when middleware or another branch set it first. The indexer,
/// `Append`, or the typed properties such as `Headers.CacheControl` set or extend the value
/// instead. The rule reports `Headers.Add` in files that use ASP.NET Core.
pub(crate) struct HeaderAddedTwiceThrows(RuleInfo);

impl HeaderAddedTwiceThrows {
    pub(crate) fn new() -> Self {
        Self(info(
            "header-added-twice-throws",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a response header is set with `Headers.Add`, which throws when the header is already present",
        ))
    }
}

impl Default for HeaderAddedTwiceThrows {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HeaderAddedTwiceThrows {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Headers.Add"]) {
            return;
        }
        if !uses_namespace(cx, "Microsoft.AspNetCore") {
            return;
        }
        for call in calls_named(cx, &["Add"]) {
            if call.receiver.is_some_and(|r| r.text().ends_with(b"Response.Headers")) && call.arg_count() == 2
            {
                cx.report(call.node, "`Headers.Add` throws if the header is already set")
                    .note("use the indexer or `Append`")
                    .emit();
            }
        }
    }
}

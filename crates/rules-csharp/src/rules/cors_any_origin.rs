use crate::syntax::{calls_named, string_value};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `AllowAnyOrigin()`, or an `Access-Control-Allow-Origin` header of `*`, lets scripts on any
/// web site read the responses of the API. For APIs that use cookies or other ambient
/// credentials, and for internal ones, a list of the origins that need access is safer.
pub(crate) struct CorsAnyOrigin(RuleInfo);

impl CorsAnyOrigin {
    pub(crate) fn new() -> Self {
        Self(info(
            "cors-any-origin",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-942"],
            "a CORS policy allows every origin",
        ))
    }
}

impl Default for CorsAnyOrigin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CorsAnyOrigin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["AllowAnyOrigin", "WithOrigins", "Add", "Append", "SetIsOriginAllowed"])
        {
            let args: Vec<_> = call.arguments().collect();
            let any = if call.named("AllowAnyOrigin") {
                true
            } else if call.named("WithOrigins") {
                args.iter().any(|a| string_value(*a).as_deref() == Some("*"))
            } else if call.named("SetIsOriginAllowed") {
                args.first().is_some_and(|a| a.text().ends_with(b"=> true"))
            } else {
                args.len() == 2
                    && args
                        .first()
                        .and_then(|a| string_value(*a))
                        .is_some_and(|h| h.eq_ignore_ascii_case("Access-Control-Allow-Origin"))
                    && string_value(args[1]).as_deref() == Some("*")
            };
            if any {
                cx.report(call.node, "every origin may read the responses")
                    .note("list the origins that need access")
                    .emit();
            }
        }
    }
}

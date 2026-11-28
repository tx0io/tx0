use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls, string_value};

/// `header('Access-Control-Allow-Origin: *')`: every web site may then read the responses
/// in its visitors' browsers. Fine for public data, wrong for anything behind a login;
/// name the allowed origins.
pub(crate) struct AnyOriginAllowed(RuleInfo);

impl AnyOriginAllowed {
    pub(crate) fn new() -> Self {
        Self(info(
            "any-origin-allowed",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-942"],
            "a response allows every origin to read it across sites",
        ))
    }
}

impl Rule for AnyOriginAllowed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = calls(cx)
            .filter(|c| c.name() == "header")
            .filter(|c| {
                c.arg(0).and_then(string_value).is_some_and(|h| {
                    let lower = h.to_ascii_lowercase().replace(' ', "");
                    lower == "access-control-allow-origin:*"
                })
            })
            .map(|c| c.node)
            .collect();
        for node in found {
            cx.report(node, "every origin may read this response")
                .note("name the origins that may read it, unless the data is public")
                .emit();
        }
    }
}

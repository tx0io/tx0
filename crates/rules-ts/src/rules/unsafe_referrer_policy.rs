use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{calls, info};
use crate::syntax::string_constant;

/// The `Referer` header tells the next site where a user came from. With the policies
/// `unsafe-url` and `no-referrer-when-downgrade`, the full URL is sent to every other site,
/// with any tokens or personal data in its path and query.
///
/// Reported are these policies given to `helmet.referrerPolicy`, to `helmet` as
/// `referrerPolicy`, or set as the `Referrer-Policy` header.
pub(crate) struct UnsafeReferrerPolicy(RuleInfo);

impl UnsafeReferrerPolicy {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsafe-referrer-policy",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-200"],
            "the referrer policy sends the full URL of pages to other sites, also over plain HTTP",
        ))
    }
}

impl Default for UnsafeReferrerPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsafeReferrerPolicy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("unsafe-url") && !text.contains("no-referrer-when-downgrade") {
            return;
        }
        let unsafe_policy = |v: tx0_syntax::SyntaxNode<'_>| {
            let values: Vec<String> = match string_constant(v) {
                Some(s) => vec![s],
                None if v.kind() == tx0_ts::kind::ARRAY_EXPR => {
                    v.children().filter_map(string_constant).collect()
                }
                None => Vec::new(),
            };
            values.iter().any(|s| s == "unsafe-url" || s == "no-referrer-when-downgrade")
        };
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let args = calls::args(call);
            let found = match target.text() {
                b"helmet.referrerPolicy" | b"referrerPolicy" => {
                    args.first().and_then(|a| calls::property(*a, "policy")).is_some_and(unsafe_policy)
                }
                b"helmet" => args
                    .first()
                    .and_then(|a| calls::property(*a, "referrerPolicy"))
                    .and_then(|r| calls::property(r, "policy"))
                    .is_some_and(unsafe_policy),
                _ => {
                    matches!(crate::syntax::callee_name(call), Some("setHeader" | "header" | "set"))
                        && args
                            .first()
                            .and_then(|a| string_constant(*a))
                            .is_some_and(|h| h.eq_ignore_ascii_case("referrer-policy"))
                        && args.get(1).copied().is_some_and(unsafe_policy)
                }
            };
            if found {
                cx.report(call, "this referrer policy sends full URLs to other sites").emit();
            }
        }
    }
}

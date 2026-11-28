use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::PROPERTY;

use super::{calls, info};

/// `Access-Control-Allow-Origin: *` lets scripts on every website read the responses of
/// the server. For a public, unauthenticated API that is intended; for anything that
/// relies on the user's network position or on credentials other than cookies, it hands
/// the data to any site the user visits.
///
/// Reported are the header set to `"*"` with `setHeader`, `header`, `set` or `append`, the
/// header given as `"*"` in an object literal, and the `cors` middleware configured with
/// `origin: "*"`.
pub(crate) struct CorsAnyOrigin(RuleInfo);

impl CorsAnyOrigin {
    pub(crate) fn new() -> Self {
        Self(info(
            "cors-any-origin",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-942"],
            "the CORS policy lets every website read the responses",
        ))
    }
}

impl Default for CorsAnyOrigin {
    fn default() -> Self {
        Self::new()
    }
}

const HEADER: &str = "access-control-allow-origin";

impl Rule for CorsAnyOrigin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR, PROPERTY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["setHeader", "header", "set", "append", "cors"]) {
            let args = calls::args(call);
            if calls::name(call) == Some(b"cors") {
                let origin = args.first().and_then(|o| calls::property(*o, "origin"));
                if let Some(origin) = origin.filter(|o| calls::string(*o).as_deref() == Some("*")) {
                    cx.report(origin, "`origin: \"*\"` lets every website read the responses").emit();
                }
                continue;
            }
            let header = args.first().and_then(|h| calls::string(*h));
            let Some(value) = args.get(1).copied() else { continue };
            if header.is_some_and(|h| h.eq_ignore_ascii_case(HEADER))
                && calls::string(value).as_deref() == Some("*")
            {
                cx.report(value, "`Access-Control-Allow-Origin: *` lets every website read the responses")
                    .emit();
            }
        }
        for property in cx.nodes_of(PROPERTY) {
            if !calls::property_name(property).is_some_and(|n| n.eq_ignore_ascii_case(HEADER.as_bytes())) {
                continue;
            }
            let Some(value) = property.children().last() else { continue };
            if calls::string(value).as_deref() == Some("*") {
                cx.report(value, "`Access-Control-Allow-Origin: *` lets every website read the responses")
                    .emit();
            }
        }
    }
}

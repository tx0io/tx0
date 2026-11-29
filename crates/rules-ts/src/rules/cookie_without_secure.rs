use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ASSIGN_EXPR, OBJECT_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::syntax::{Constant, constant, operation, unparen};

/// A cookie without the `Secure` attribute is also sent over plain HTTP, where anyone on
/// the network can read it, and a session cookie read that way lets them take over the
/// session.
///
/// Reported are calls of a `cookie` method, as Express's `res.cookie(name, value,
/// options)`, whose options are an object literal without `secure` or with `secure:
/// false`, and assignments of a literal to `document.cookie` that lack `secure`, unless
/// they delete the cookie with `max-age=0` or an expiry in 1970. Options spread from
/// another object may set it and are left alone.
pub(crate) struct CookieWithoutSecure(RuleInfo);

impl CookieWithoutSecure {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-without-secure",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-614"],
            "a cookie is set without the `secure` attribute",
        ))
    }
}

impl Default for CookieWithoutSecure {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CookieWithoutSecure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR, ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["cookie"]) {
            if calls::receiver(call).is_none() {
                continue;
            }
            let args = calls::args(call);
            let Some(options) = args.get(2).map(|o| unparen(*o)).filter(|o| o.kind() == OBJECT_EXPR) else {
                continue;
            };
            if options.children().any(|m| m.kind() == SPREAD_ELEMENT) {
                continue;
            }
            match calls::property(options, "secure") {
                None => cx.report(options, "these cookie options do not set `secure: true`").emit(),
                Some(value) if constant(value) == Some(Constant::Bool(false)) => {
                    cx.report(value, "`secure: false` lets the cookie travel over plain HTTP").emit();
                }
                Some(_) => {}
            }
        }
        for assignment in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assignment).filter(|op| op.operator == "=") else { continue };
            if calls::path(op.left).is_none_or(|p| p != [&b"document"[..], b"cookie"]) {
                continue;
            }
            let Some(text) = calls::string(op.right) else { continue };
            let attributes: Vec<String> =
                text.split(';').skip(1).map(|p| p.trim().to_ascii_lowercase()).collect();
            let secure = attributes.iter().any(|a| a == "secure");
            // A cookie that expires at once is being deleted.
            let deleted = attributes.iter().any(|a| a.replace(' ', "") == "max-age=0" || a.contains("1970"));
            if !secure && !deleted {
                cx.report(op.right, "this cookie is set without `Secure`").emit();
            }
        }
    }
}

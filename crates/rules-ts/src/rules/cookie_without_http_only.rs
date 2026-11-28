use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::PROPERTY;

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// A cookie without `HttpOnly` can be read by every script in the page, so a single
/// cross-site scripting flaw is enough to steal it. Session cookies in particular are
/// meant to be sent by the browser, not read by scripts.
///
/// Reported is the option `httpOnly: false`, as written for Express's `res.cookie`, for
/// the cookie of `express-session` and for similar libraries.
pub(crate) struct CookieWithoutHttpOnly(RuleInfo);

impl CookieWithoutHttpOnly {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-without-http-only",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-1004"],
            "a cookie is set with `httpOnly` turned off, so scripts can read it",
        ))
    }
}

impl Default for CookieWithoutHttpOnly {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CookieWithoutHttpOnly {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for property in cx.nodes_of(PROPERTY) {
            let name = calls::property_name(property);
            if !name.is_some_and(|n| n.eq_ignore_ascii_case(b"httpOnly")) {
                continue;
            }
            let Some(value) = property.children().last() else { continue };
            if constant(value) == Some(Constant::Bool(false)) {
                cx.report(property, "`httpOnly: false` lets every script in the page read this cookie")
                    .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::cookies_without;
use crate::scope::Scopes;

/// A cookie without the `Secure` flag is also sent over plain HTTP, where anyone on the
/// network can read it, and a session cookie read that way gives the session away.
///
/// A cookie created in a method is reported when the method never calls `setSecure` on it
/// with anything but `false`, and does not hand it to other code that might.
pub(crate) struct CookieNotSecure(RuleInfo);

impl CookieNotSecure {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-sent-over-http",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-614"],
            "a cookie is created without the flag that keeps it off plain HTTP",
        ))
    }
}

impl Default for CookieNotSecure {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CookieNotSecure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cookies_without(cx, &scopes, "setSecure") {
            cx.report(expr, "this cookie is also sent over unencrypted connections")
                .note("`setSecure(true)` limits it to HTTPS")
                .emit();
        }
    }
}

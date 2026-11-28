use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Without `HttpOnly`, any script running in the page, injected ones included, can read the
/// cookie through `document.cookie`. Session cookies in particular are kept from scripts.
pub(crate) struct CookieScriptReadable(RuleInfo);

impl CookieScriptReadable {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-readable-by-scripts",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-1004"],
            "a cookie is marked as not `HttpOnly`, so scripts in the page can read it",
        ))
    }
}

impl Default for CookieScriptReadable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CookieScriptReadable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        super::cookie_not_secure::report_flag(
            cx,
            &["setHttpOnly"],
            &["httpOnly", "isHttpOnly"],
            "HttpOnly",
            "can be read by scripts in the page",
        );
    }
}

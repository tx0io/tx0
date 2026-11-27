use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::cookies_without;
use crate::scope::Scopes;

/// A cookie without the `HttpOnly` flag can be read by scripts in the page, so a script
/// injected through a cross-site scripting flaw can copy it, a session cookie included.
///
/// A cookie created in a method is reported when the method never calls `setHttpOnly` on it
/// with anything but `false`, and does not hand it to other code that might. Cookies that
/// scripts are meant to read, such as some anti-forgery tokens, are a deliberate exception,
/// so the rule is in the strict tier.
pub(crate) struct CookieScriptReadable(RuleInfo);

impl CookieScriptReadable {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-script-readable",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-1004"],
            "a cookie is created that scripts in the page can read",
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
        let scopes = Scopes::of(cx);
        for expr in cookies_without(cx, &scopes, "setHttpOnly") {
            cx.report(expr, "scripts in the page can read this cookie")
                .note("`setHttpOnly(true)` hides it from scripts")
                .emit();
        }
    }
}

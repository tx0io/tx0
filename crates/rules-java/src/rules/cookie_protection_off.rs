use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{FALSE_KW, LITERAL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls_named, one_line, unparen};

/// `cookie.setSecure(false)` lets the browser send the cookie over plain HTTP, where anyone
/// on the network can read it (CWE-614), and `cookie.setHttpOnly(false)` lets scripts of
/// the page read it, which a cross-site scripting flaw then exploits (CWE-1004). Both
/// flags are on for session and other sensitive cookies.
pub(crate) struct CookieProtectionOff(RuleInfo);

impl CookieProtectionOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-protection-off",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-614", "cwe-1004"],
            "a cookie's `Secure` or `HttpOnly` flag is switched off explicitly",
        ))
    }
}

impl Default for CookieProtectionOff {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CookieProtectionOff {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["setSecure", "setHttpOnly"]) {
            let flag = if call.named("setSecure") {
                "Secure"
            } else if call.named("setHttpOnly") {
                "HttpOnly"
            } else {
                continue;
            };
            let Some(receiver) = call.receiver else { continue };
            let off = call.arg_count() == 1
                && call.arguments().next().map(unparen).is_some_and(|a| {
                    a.kind() == LITERAL && a.first_token().is_some_and(|t| t.kind() == FALSE_KW)
                });
            if !off || !one_line(cx, receiver).to_ascii_lowercase().contains("cookie") {
                continue;
            }
            cx.report(expr, format!("the `{flag}` flag of this cookie is switched off"))
                .note(if flag == "Secure" {
                    "the cookie is then sent over plain HTTP"
                } else {
                    "scripts of the page can then read the cookie"
                })
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, FALSE_KW, LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{cookies_without, string_value};
use crate::scope::Scopes;
use crate::syntax::{calls_named, one_line, unparen};

/// `cookie.setSecure(false)` lets the browser send the cookie over plain HTTP, where anyone
/// on the network can read it (CWE-614), and `cookie.setHttpOnly(false)` lets scripts of
/// the page read it, which a cross-site scripting flaw then exploits (CWE-1004). Both
/// flags are on for session and other sensitive cookies.
///
/// Reported are `setSecure(false)` and `setHttpOnly(false)` on a cookie, and a servlet or
/// `java.net.HttpCookie` created in a method that never calls `setSecure` or `setHttpOnly`
/// on it and does not hand it to code other than `addCookie`, which might. Cookies named
/// after an anti-forgery token are meant to be read by scripts and need no `HttpOnly`.
pub(crate) struct CookieProtectionOff(RuleInfo);

impl CookieProtectionOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-protection-off",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-614", "cwe-1004"],
            "a cookie's `Secure` or `HttpOnly` flag is switched off or never switched on",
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
        let scopes = Scopes::of(cx);
        let insecure = cookies_without(cx, &scopes, "setSecure");
        let readable: Vec<SyntaxNode<'_>> =
            cookies_without(cx, &scopes, "setHttpOnly").into_iter().filter(|c| !forgery_token(*c)).collect();
        let mut cookies: Vec<SyntaxNode<'_>> = insecure.iter().chain(&readable).copied().collect();
        cookies.sort_by_key(|c| c.text_range().start);
        cookies.dedup();
        for cookie in cookies {
            let message = match (insecure.contains(&cookie), readable.contains(&cookie)) {
                (true, true) => {
                    "this cookie is also sent over unencrypted connections, and scripts in the page can read it"
                }
                (true, false) => "this cookie is also sent over unencrypted connections",
                _ => "scripts in the page can read this cookie",
            };
            cx.report(cookie, message)
                .note("`setSecure(true)` limits a cookie to HTTPS, `setHttpOnly(true)` hides it from scripts")
                .emit();
        }
    }
}

/// Whether a cookie is named after an anti-forgery token, which scripts are meant to read.
fn forgery_token(cookie: SyntaxNode<'_>) -> bool {
    cookie.child(ARG_LIST).and_then(SyntaxNode::first_child).and_then(string_value).is_some_and(|name| {
        let lower = name.to_ascii_lowercase();
        lower.contains("csrf") || lower.contains("xsrf")
    })
}

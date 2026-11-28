use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, IDENT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::operation;

/// `Secure = false` lets the cookie travel over plain HTTP, where anyone on the way can read
/// it; `HttpOnly = false` lets scripts on the page read it, so an injected script can steal
/// a session. Both default to the safer value in current ASP.NET Core for authentication
/// cookies; setting them to `false` turns that off.
pub(crate) struct CookieProtectionOff(RuleInfo);

impl CookieProtectionOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-protection-off",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-614"],
            "a cookie is set to be sent without TLS or to be readable by scripts",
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
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let Some(target) = op.left.tokens().filter(|t| t.kind() == IDENT).last() else { continue };
            if op.operator != "=" || op.right.text() != b"false" {
                continue;
            }
            let what = match target.text() {
                b"Secure" => "is sent over plain HTTP too",
                b"HttpOnly" => "can be read by scripts",
                _ => continue,
            };
            let cookie = assign
                .ancestors()
                .take(6)
                .any(|a| a.text().windows(6).any(|w| w.eq_ignore_ascii_case(b"cookie")));
            if cookie {
                cx.report(assign, format!("this cookie {what}")).emit();
            }
        }
    }
}

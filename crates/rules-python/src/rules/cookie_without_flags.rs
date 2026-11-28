use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{has_unpacked_keywords, keyword, method_call};

use super::info;

/// A cookie without the `Secure` flag is also sent over plain HTTP, where anyone on the way
/// can read it, and one without `HttpOnly` can be read by scripts on the page, so a single
/// injected script can steal a session. Reported are `set_cookie` calls that do not pass
/// `secure` or `httponly` and no `**kwargs`, with at least a name and a value. Cookies that scripts must read on purpose can
/// pass `httponly=False` to say so.
pub(crate) struct CookieWithoutFlags(RuleInfo);

impl CookieWithoutFlags {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-without-flags",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-614", "cwe-1004"],
            "a cookie is set without `secure` or without `httponly`",
        ))
    }
}

impl Default for CookieWithoutFlags {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CookieWithoutFlags {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, b"set_cookie")) = method_call(call) else { continue };
            // `CookieJar.set_cookie(cookie)` stores a finished cookie object.
            if has_unpacked_keywords(call) || crate::api::arguments(call).len() < 2 {
                continue;
            }
            let missing: Vec<&str> = [("secure", &b"secure"[..]), ("httponly", b"httponly")]
                .into_iter()
                .filter(|(_, name)| keyword(call, name).is_none())
                .map(|(text, _)| text)
                .collect();
            if missing.is_empty() {
                continue;
            }
            let list = missing.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" and ");
            cx.report(call, format!("this cookie is set without {list}")).emit();
        }
    }
}

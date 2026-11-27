use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ARRAY_EXPR, TRUE_KW};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls, literal_keyword, string_value, unparen};

/// `setcookie('session', $id)`: a cookie without the `secure` flag is also sent over plain
/// HTTP, and one without `httponly` can be read by scripts in the page, so an injected
/// script can steal it. Both flags, as arguments or in the options array, protect it.
pub(crate) struct CookieWithoutProtection(RuleInfo);

impl CookieWithoutProtection {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-without-protection",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-614"],
            "a cookie is set without the secure and httponly flags",
        ))
    }
}

impl Rule for CookieWithoutProtection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for call in calls(cx).filter(|c| matches!(c.name(), "setcookie" | "setrawcookie")) {
            if call.has_unusual_args() {
                continue;
            }
            let protected = match call.arg(2).map(unparen) {
                Some(options) if options.kind() == ARRAY_EXPR => {
                    let text = String::from_utf8_lossy(options.text()).to_ascii_lowercase();
                    text.contains("secure") && text.contains("httponly")
                }
                _ => {
                    let flag = |i| {
                        call.arg(i).is_some_and(|a| {
                            literal_keyword(a) == Some(TRUE_KW)
                                || string_value(a).is_none() && literal_keyword(a).is_none()
                        })
                    };
                    flag(5) && flag(6)
                }
            };
            if !protected {
                found.push(call.node);
            }
        }
        for node in found {
            cx.report(node, "this cookie is set without both `secure` and `httponly`")
                .note("without them the cookie travels over plain HTTP and scripts in the page can read it")
                .emit();
        }
    }
}

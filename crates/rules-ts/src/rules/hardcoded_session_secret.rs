use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARRAY_EXPR, CALL_EXPR};

use super::hardcoded_jwt_secret::{Literal, literal_key};
use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `app.use(session({ secret: "keyboard cat" }))`: the session middleware signs the session
/// cookie with this secret. Whoever reads it in the source or its history can sign cookies
/// of their own and act as any user (CWE-798). A fallback such as
/// `process.env.SESSION_SECRET || "dev"` does the same wherever the variable is missing.
///
/// Reported are the `secret` option of `session(...)` in files that use `express-session`,
/// and the `secret` and `keys` options of `cookieSession(...)` in files that use
/// `cookie-session`, when the value is a non-empty string literal, a constant initialized
/// with one, `||` or `??` with one on the right, or an array of such values. Test files
/// are left alone.
pub(crate) struct HardcodedSessionSecret(RuleInfo);

impl HardcodedSessionSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-session-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "session cookies are signed with a secret written in the source",
        ))
    }
}

impl Default for HardcodedSessionSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedSessionSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["express-session", "cookie-session"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() {
            return;
        }
        let express = cx.text_has("express-session");
        let cookie = cx.text_has("cookie-session");
        if !express && !cookie {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, &["session", "cookieSession"]) {
            let options: &[&str] = match calls::name(call) {
                Some(b"session") if express => &["secret"],
                Some(b"cookieSession") if cookie => &["secret", "keys"],
                _ => continue,
            };
            let Some(first) = calls::args(call).first().copied() else { continue };
            for option in options {
                let Some(value) = calls::property(first, option) else { continue };
                let value = unparen(value);
                let values: Vec<_> =
                    if value.kind() == ARRAY_EXPR { value.children().collect() } else { vec![value] };
                for v in values {
                    if let Some(how) = literal_key(&scopes, v) {
                        found.push((v, how));
                    }
                }
            }
        }
        for (value, how) in found {
            let message = match how {
                Literal::Direct => "this session secret is written in the source",
                Literal::Fallback => "this session secret falls back to a value written in the source",
            };
            cx.report(value, message)
                .note("read the secret from the environment or a secret store, and fail when it is missing")
                .emit();
        }
    }
}

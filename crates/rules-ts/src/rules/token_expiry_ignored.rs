use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, TRUE_KW};

use super::{calls, info};
use crate::syntax::unparen;

/// `jwt.verify(token, secret, { ignoreExpiration: true })`: the expiry is what limits how
/// long a stolen or leaked token works. Without the check, a token stays valid for good,
/// also after the user logged out or lost access (CWE-613).
///
/// Reported are calls of `verify` given an options object with `ignoreExpiration: true`,
/// as the `jsonwebtoken` package takes it. Test files are left alone.
pub(crate) struct TokenExpiryIgnored(RuleInfo);

impl TokenExpiryIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "token-expiry-ignored",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-613"],
            "a JSON web token is verified without checking its expiry",
        ))
    }
}

impl Default for TokenExpiryIgnored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TokenExpiryIgnored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&["ignoreExpiration"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() {
            return;
        }
        let mut found = Vec::new();
        for call in calls::named(cx, &["verify"]) {
            for arg in calls::args(call).into_iter().skip(1) {
                let Some(value) = calls::property(unparen(arg), "ignoreExpiration") else { continue };
                if unparen(value).first_token().is_some_and(|t| t.kind() == TRUE_KW)
                    && unparen(value).first_token() == unparen(value).last_token()
                {
                    found.push(value);
                }
            }
        }
        for value in found {
            cx.report(value, "this token is accepted however long ago it expired")
                .note("keep the expiry check; allow for clock differences with `clockTolerance`")
                .emit();
        }
    }
}

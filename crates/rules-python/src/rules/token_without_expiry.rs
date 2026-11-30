use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DICT_ENTRY, DICT_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

/// `jwt.encode({"sub": user.id}, key, algorithm="HS256")`: a token without an expiry works
/// for as long as the key is unchanged. One that leaks through a log, a browser or a proxy
/// cannot be withdrawn short of changing the key for everyone (CWE-613). An `exp` claim
/// sets how long it is valid.
///
/// Reported are calls of `PyJWT`'s `jwt.encode` whose payload is a dict display with
/// string keys only, none of them `exp`, and without `**` unpacking. Tokens that are meant
/// to last, such as keys for other services, are made this way on purpose, which is why
/// the rule is strict. Test files are left alone.
pub(crate) struct TokenWithoutExpiry(RuleInfo);

impl TokenWithoutExpiry {
    pub(crate) fn new() -> Self {
        Self(info(
            "token-without-expiry",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-613"],
            "a JSON web token is made without an expiry, so it stays valid for good",
        ))
    }
}

impl Default for TokenWithoutExpiry {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TokenWithoutExpiry {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("jwt") || cx.in_test_file() {
            return;
        }
        let mut scopes = None;
        let mut found = Vec::new();
        for (call, _) in calls_named(cx, &mut scopes, &["jwt.encode", "jwt.api_jwt.encode"]) {
            let Some(payload) = Args::of(call).and_then(|a| a.get(0, "payload")).map(unparen) else {
                continue;
            };
            if payload.kind() != DICT_EXPR {
                continue;
            }
            let mut keys = Vec::new();
            let mut plain = true;
            for entry in payload.children() {
                let key = (entry.kind() == DICT_ENTRY)
                    .then(|| entry.first_child().map(unparen).and_then(string_value))
                    .flatten();
                match key {
                    Some(k) => keys.push(k.value),
                    None => plain = false,
                }
            }
            if plain && !keys.iter().any(|k| k.as_slice() == b"exp") {
                found.push(call);
            }
        }
        for call in found {
            cx.report(call, "this token has no expiry and stays valid for as long as the key does")
                .note("add an `exp` claim, such as `datetime.now(timezone.utc) + timedelta(hours=1)`")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, OBJECT_EXPR, PROPERTY, SHORTHAND_PROPERTY};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `jwt.sign({ id: user.id, password: user.password }, key)`: the payload of a JSON web
/// token is only encoded, not encrypted. Whoever holds the token, the browser, its
/// extensions, logs and proxies on the way, can read the password or its hash, and a hash
/// can be cracked offline (CWE-200).
///
/// Reported are properties named for a password (`password`, `passwordHash`,
/// `hashedPassword`, `pwd`, ...) in an object literal given as the payload of `sign` from
/// `jsonwebtoken`.
pub(crate) struct PasswordInTokenPayload(RuleInfo);

impl PasswordInTokenPayload {
    pub(crate) fn new() -> Self {
        Self(info(
            "password-in-token-payload",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-200"],
            "a password or password hash is put into the readable payload of a JSON web token",
        ))
    }
}

impl Default for PasswordInTokenPayload {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a property name says it holds a password.
fn password_name(name: &[u8]) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.windows(8).any(|w| w == b"password") || matches!(lower.as_slice(), b"pwd" | b"passwd" | b"pass")
}

impl Rule for PasswordInTokenPayload {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["jsonwebtoken"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("jsonwebtoken") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, &["sign"]) {
            if calls::callee(call).and_then(|c| calls::qualified(&scopes, c)).as_deref()
                != Some("jsonwebtoken.sign")
            {
                continue;
            }
            let Some(payload) =
                calls::args(call).first().map(|p| unparen(*p)).filter(|p| p.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            for property in payload.children() {
                let name = match property.kind() {
                    k if k == PROPERTY => calls::property_name(property),
                    k if k == SHORTHAND_PROPERTY => Some(property.text().to_vec()),
                    _ => None,
                };
                if name.is_some_and(|n| password_name(&n)) {
                    found.push(property);
                }
            }
        }
        for property in found {
            cx.report(
                property,
                "the payload of a token can be read by whoever holds it, so this password is exposed",
            )
            .note("put only an id and the claims needed into the token, and look the rest up on the server")
            .emit();
        }
    }
}

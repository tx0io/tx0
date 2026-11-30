use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ARROW_FUNCTION, CALL_EXPR, FUNCTION_EXPR, OBJECT_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::syntax::unparen;

/// `jwt.sign({ sub: user.id }, secret)`: a token without an expiry works for as long as
/// the key is unchanged. One that leaks through a log, a browser or a proxy cannot be
/// withdrawn short of changing the key for everyone (CWE-613). `expiresIn` sets how long it
/// is valid.
///
/// Reported are calls of `jwt.sign` or `jsonwebtoken.sign` whose payload is an object
/// literal without an `exp` property and without spreads, and that have no options or
/// options in an object literal without `expiresIn` and without spreads. Tokens that are
/// meant to last, such as keys for other services, are made this way on purpose, which is
/// why the rule is strict. Test files are left alone.
pub(crate) struct TokenWithoutExpiry(RuleInfo);

impl TokenWithoutExpiry {
    pub(crate) fn new() -> Self {
        Self(info(
            "token-without-expiry",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-613"],
            "a JSON web token is signed without an expiry, so it stays valid for good",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&["sign"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || (!cx.text_has("jwt") && !cx.text_has("jsonwebtoken")) {
            return;
        }
        let mut found = Vec::new();
        for call in calls::named(cx, &["sign"]) {
            if call.kind() != CALL_EXPR {
                continue;
            }
            let Some(path) = calls::callee(call).and_then(calls::path) else { continue };
            if !(calls::ends_with(&path, &["jwt", "sign"])
                || calls::ends_with(&path, &["jsonwebtoken", "sign"]))
            {
                continue;
            }
            let args = calls::args(call);
            let Some(payload) = args.first().map(|a| unparen(*a)) else { continue };
            if !literal_without(payload, "exp") {
                continue;
            }
            let options = args.get(2).map(|a| unparen(*a));
            let no_expiry = match options {
                None => args.len() == 2,
                Some(o) if o.kind() == ARROW_FUNCTION || o.kind() == FUNCTION_EXPR => true,
                Some(o) => literal_without(o, "expiresIn"),
            };
            if no_expiry {
                found.push(call);
            }
        }
        for call in found {
            cx.report(call, "this token has no expiry and stays valid for as long as the key does")
                .note("give it a lifetime with the option `expiresIn`")
                .emit();
        }
    }
}

/// Whether an expression is an object literal without spreads that lacks a property.
fn literal_without(object: SyntaxNode<'_>, name: &str) -> bool {
    object.kind() == OBJECT_EXPR
        && !object.children().any(|m| m.kind() == SPREAD_ELEMENT)
        && calls::property(object, name).is_none()
}

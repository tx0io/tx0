use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR, NAME_REF};

use super::digest_compared_with_equals::const_value;
use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `jwt.sign(payload, "s3cret")`: with a symmetric algorithm the same key signs and
/// verifies tokens, so a key in the source lets everyone who can read it mint tokens that
/// pass, for any user (CWE-798). A fallback such as `process.env.JWT_SECRET || "dev-secret"`
/// does the same wherever the variable is missing, which is how it reaches production.
///
/// Reported are the keys of `jwt.sign` and `jwt.verify` (also through `jsonwebtoken`) that
/// are a non-empty string literal, a constant initialized with one, or `||` or `??` with
/// one on the right. Test files are left alone.
pub(crate) struct HardcodedJwtSecret(RuleInfo);

impl HardcodedJwtSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-jwt-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a JSON Web Token is signed or checked with a key written in the source",
        ))
    }
}

impl Default for HardcodedJwtSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedJwtSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&["sign", "verify"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || (!cx.text_has("jwt") && !cx.text_has("jsonwebtoken")) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, &["sign", "verify"]) {
            if call.kind() != CALL_EXPR {
                continue;
            }
            let Some(path) = calls::callee(call).and_then(calls::path) else { continue };
            let jwt = ["jwt", "jsonwebtoken"]
                .iter()
                .any(|m| calls::ends_with(&path, &[m, "sign"]) || calls::ends_with(&path, &[m, "verify"]));
            if !jwt {
                continue;
            }
            let Some(key) = calls::args(call).get(1).copied() else { continue };
            if let Some(how) = literal_key(&scopes, key) {
                found.push((key, how));
            }
        }
        for (key, how) in found {
            let message = match how {
                Literal::Direct => "this token key is written in the source",
                Literal::Fallback => "this token key falls back to a value written in the source",
            };
            cx.report(key, message)
                .note("read the key from the environment or a secret store, and fail when it is missing")
                .emit();
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Literal {
    Direct,
    Fallback,
}

/// How a key is written in the source, if it is: as a non-empty string, directly or
/// through a constant, or as the fallback of `||` or `??`.
pub(super) fn literal_key(scopes: &Scopes<'_>, key: SyntaxNode<'_>) -> Option<Literal> {
    let key = unparen(key);
    let filled = |n: SyntaxNode<'_>| calls::string(n).is_some_and(|s| !s.is_empty());
    if filled(key) {
        return Some(Literal::Direct);
    }
    if key.kind() == NAME_REF {
        let value = const_value(scopes, key).map(unparen)?;
        return literal_key(scopes, value).filter(|_| value.kind() != NAME_REF);
    }
    let op = operation(key).filter(|_| key.kind() == BINARY_EXPR)?;
    (matches!(op.operator, "||" | "??") && filled(unparen(op.right))).then_some(Literal::Fallback)
}

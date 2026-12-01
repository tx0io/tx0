use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, MEMBER_EXPR, NAME_REF};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::{enclosing_function, unparen};

/// `const user = jwt.decode(req.headers.authorization)`: `decode` of `jsonwebtoken` reads
/// the payload without checking the signature, so whoever sends the request can write any
/// user id, role or expiry into it (CWE-347). `jwt.verify` checks the signature and
/// returns the same payload.
///
/// Reported are calls of `decode` from `jsonwebtoken` whose token is read from the headers,
/// cookies, query, body or parameters of a request (`req`, `request` or a Koa `ctx`),
/// directly or through local variables, in a function that calls no `verify`, in a file
/// that calls no `verify` either. Code that decodes a token to pick the key before
/// verifying it calls `verify` and is left alone, and so are test files.
pub(crate) struct JwtDecodedWithoutVerify(RuleInfo);

impl JwtDecodedWithoutVerify {
    pub(crate) fn new() -> Self {
        Self(info(
            "jwt-decoded-without-verify",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-347"],
            "a JSON web token from a request is decoded without verifying its signature",
        ))
    }
}

impl Default for JwtDecodedWithoutVerify {
    fn default() -> Self {
        Self::new()
    }
}

/// Parts of a request a client writes freely.
const PARTS: &[&[u8]] =
    &[b"headers", b"cookies", b"signedCookies", b"query", b"body", b"params", b"header", b"get"];

/// Whether an expression reads from a part of a request, directly or through the
/// initializers of local variables, up to `depth` names deep.
fn from_request(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u8) -> bool {
    let expr = unparen(expr);
    let nodes = std::iter::once(expr).chain(expr.descendants());
    for node in nodes {
        if node.kind() == MEMBER_EXPR
            && let Some(path) = calls::path(node)
            && path.len() >= 2
            && matches!(path[0], b"req" | b"request" | b"ctx")
            && PARTS.contains(&path[1])
        {
            return true;
        }
        if node.kind() == NAME_REF
            && depth > 0
            && let Some(value) = calls::single_value(scopes, node)
            && from_request(scopes, value, depth - 1)
        {
            return true;
        }
    }
    false
}

/// Whether a node holds a call of a function or method named `verify` or `jwtVerify`.
fn calls_verify(node: SyntaxNode<'_>) -> bool {
    node.descendants()
        .filter(|n| n.kind() == CALL_EXPR)
        .any(|c| matches!(calls::name(c), Some(b"verify" | b"jwtVerify" | b"verifyAsync")))
}

impl Rule for JwtDecodedWithoutVerify {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["jsonwebtoken"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !cx.text_has("jsonwebtoken") || cx.text_has("verify(") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, &["decode"]) {
            if call.kind() != CALL_EXPR {
                continue;
            }
            let Some(callee) = calls::callee(call) else { continue };
            if calls::qualified(&scopes, callee).as_deref() != Some("jsonwebtoken.decode") {
                continue;
            }
            let Some(token) = calls::args(call).first().copied() else { continue };
            if !from_request(&scopes, token, 3) {
                continue;
            }
            if enclosing_function(call).is_some_and(calls_verify) {
                continue;
            }
            found.push(call);
        }
        for call in found {
            cx.report(call, "this token comes from the request and is decoded without checking its signature")
                .note("use `jwt.verify(token, key, { algorithms: [...] })`, which returns the payload only for a valid signature")
                .emit();
        }
    }
}

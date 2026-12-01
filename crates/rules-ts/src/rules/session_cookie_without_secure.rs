use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, OBJECT_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::{Constant, constant, unparen};

/// `app.use(session({ secret, resave: false, saveUninitialized: false }))`: the cookie of
/// `express-session` has `secure: false` unless told otherwise, so the browser also sends
/// the session id over plain HTTP, where anyone on the network can read it and take over
/// the session (CWE-614).
///
/// Reported are calls of the function `express-session` exports whose options are an
/// object literal without a `cookie` option, or whose `cookie` is an object literal without
/// `secure` or with `secure: false`. A `secure` set from an expression, as
/// `process.env.NODE_ENV === "production"`, or `"auto"`, counts as set; options spread
/// from another object or held in a variable may set it and are left alone, and so are
/// test files.
pub(crate) struct SessionCookieWithoutSecure(RuleInfo);

impl SessionCookieWithoutSecure {
    pub(crate) fn new() -> Self {
        Self(info(
            "session-cookie-without-secure",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-614"],
            "the session cookie of `express-session` is left without `secure`, so it also travels over plain HTTP",
        ))
    }
}

impl Default for SessionCookieWithoutSecure {
    fn default() -> Self {
        Self::new()
    }
}

/// An object literal without spread elements.
fn plain_object(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let node = unparen(node);
    (node.kind() == OBJECT_EXPR && !node.children().any(|m| m.kind() == SPREAD_ELEMENT)).then_some(node)
}

impl Rule for SessionCookieWithoutSecure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["express-session"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !cx.text_has("express-session") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = calls::callee(call) else { continue };
            if calls::qualified(&scopes, callee).as_deref() != Some("express-session") {
                continue;
            }
            let Some(options) = calls::args(call).first().copied().and_then(plain_object) else { continue };
            match calls::property(options, "cookie") {
                None => found
                    .push((options, "these session options set no `cookie`, so its `secure` stays `false`")),
                Some(cookie) => {
                    let Some(cookie) = plain_object(cookie) else { continue };
                    match calls::property(cookie, "secure") {
                        None => found.push((
                            cookie,
                            "this session cookie does not set `secure`, which is `false` by default",
                        )),
                        Some(value) if constant(value) == Some(Constant::Bool(false)) => {
                            found.push((
                                value,
                                "`secure: false` lets the session cookie travel over plain HTTP",
                            ));
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message)
                .note("set `cookie: { secure: true }`, or `secure: \"auto\"` behind a proxy that sets `X-Forwarded-Proto`")
                .emit();
        }
    }
}

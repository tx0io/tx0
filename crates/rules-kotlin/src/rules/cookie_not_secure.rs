use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A cookie without the `Secure` attribute travels over plain HTTP as well, where anyone on
/// the network can read it. Reported for `setSecure(false)`, `secure = false` on a cookie and
/// the `secure = false` argument of a cookie constructor.
pub(crate) struct CookieNotSecure(RuleInfo);

impl CookieNotSecure {
    pub(crate) fn new() -> Self {
        Self(info(
            "cookie-sent-over-http",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-614"],
            "a cookie is marked as not secure, so it is also sent over unencrypted connections",
        ))
    }
}

impl Default for CookieNotSecure {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CookieNotSecure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        report_flag(
            cx,
            &["setSecure"],
            &["secure", "isSecure"],
            "Secure",
            "is sent over unencrypted connections too",
        );
    }
}

/// Reports `setter(false)` calls, `property = false` assignments and `property = false`
/// arguments of cookie constructors, for one cookie attribute.
pub(crate) fn report_flag(
    cx: &mut Context<'_>,
    setters: &[&str],
    properties: &[&str],
    attribute: &str,
    effect: &str,
) {
    let off = |e: tx0_syntax::SyntaxNode<'_>| is_literal(e, &[FALSE_KW]);
    let mut found = Vec::new();
    for node in cx.nodes_of(CALL_EXPR) {
        let Some(call) = Call::of(node) else { continue };
        let Some(name) = call.name() else { continue };
        if setters.contains(&name)
            && call.arg_count() == 1
            && call.args().first().is_some_and(|a| off(*a))
            && call.callee.kind() == DOT_EXPR
            && cookie_like(call.callee)
        {
            found.push(node);
            continue;
        }
        if name.ends_with("Cookie") || name == "Cookie" {
            for property in properties {
                if let Some(arg) =
                    call.node.child(ARG_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children).find(
                        |a| {
                            a.first_token().is_some_and(|t| token_text(t) == *property)
                                && a.children().last().is_some_and(off)
                        },
                    )
                {
                    found.push(arg);
                }
            }
        }
    }
    for node in cx.nodes_of(ASSIGNMENT) {
        let Some((target, value)) = operands(node) else { continue };
        let member = match target.kind() {
            DOT_EXPR | SAFE_EXPR => target.last_token().map(token_text),
            _ => None,
        };
        if member.is_some_and(|m| properties.contains(&m)) && off(value) && cookie_like(target) {
            found.push(node);
        }
    }
    for node in found {
        cx.report(node, format!("the cookie is set without `{attribute}`, so it {effect}")).emit();
    }
}

/// Whether the receiver of `x.secure` looks like a cookie: its name mentions one.
fn cookie_like(target: tx0_syntax::SyntaxNode<'_>) -> bool {
    target.first_child().is_some_and(|r| text(r).to_ascii_lowercase().contains("cookie"))
}

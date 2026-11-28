use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, NAME_REF, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, calls_named, enclosing_body, mentions, unparen};

use super::info;

/// `return Redirect(returnUrl);` with `returnUrl` from the request sends users wherever the
/// link says, which phishing pages use to borrow the trust of the site. `LocalRedirect`, or
/// a check with `Url.IsLocalUrl` first, keeps redirects on the site. The rule reports
/// `Redirect` and `RedirectPermanent` given a parameter of the enclosing method that the
/// method never checks with `IsLocalUrl`.
pub(crate) struct OpenRedirect(RuleInfo);

impl OpenRedirect {
    pub(crate) fn new() -> Self {
        Self(info(
            "open-redirect",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-601"],
            "an action redirects to a URL taken from its parameters without checking that it is local",
        ))
    }
}

impl Default for OpenRedirect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OpenRedirect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Redirect", "RedirectPermanent"]) {
            if call.receiver.is_some_and(|r| r.text() != b"this" && r.text() != b"base") {
                continue;
            }
            let Some(target) = call.arguments().next().map(unparen).filter(|t| t.kind() == NAME_REF) else {
                continue;
            };
            let Some(method) = enclosing_body(call.node).filter(|m| m.kind() == METHOD_DECL) else {
                continue;
            };
            let is_param = method
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .any(|p| p.child(NAME).is_some_and(|n| n.text() == target.text()));
            if !is_param {
                continue;
            }
            let checked = method
                .descendants()
                .filter_map(Call::of)
                .any(|c| c.named("IsLocalUrl") && mentions(c.args, target.text()));
            if !checked {
                let shown = String::from_utf8_lossy(target.text()).into_owned();
                cx.report(
                    call.node,
                    format!("the redirect target `{shown}` comes from the request and is not checked"),
                )
                .note("use `LocalRedirect` or check with `Url.IsLocalUrl`")
                .emit();
            }
        }
    }
}

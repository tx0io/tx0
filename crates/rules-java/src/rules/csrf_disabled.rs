use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LAMBDA_EXPR, METHOD_REF};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `http.csrf().disable()` and its lambda forms turn off Spring Security's protection
/// against cross-site request forgery: another site can then make a logged-in browser send
/// requests that change state, with the user's cookies attached.
///
/// For an API that takes no cookies, only tokens in headers, this is safe, which the rule
/// cannot see, so it is not in the default tier.
pub(crate) struct CsrfDisabled(RuleInfo);

impl CsrfDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "forgery-protection-off",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-352"],
            "the protection against cross-site request forgery is switched off",
        ))
    }
}

impl Default for CsrfDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CsrfDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["disable", "csrf"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["disable", "csrf"]) {
            if call.named("disable") {
                let on_csrf = call
                    .receiver
                    .and_then(|r| Call::of(unparen(r)))
                    .is_some_and(|c| c.named("csrf") && c.arg_count() == 0);
                if on_csrf && call.arg_count() == 0 {
                    found.push(node);
                }
            } else if call.arg_count() == 1 && call.arguments().next().is_some_and(disables) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the protection against cross-site request forgery is turned off")
                .note("browsers send cookies with requests that other sites start, and this protection tells them apart")
                .emit();
        }
    }
}

/// Whether the argument of `csrf(...)` disables it: `Configurer::disable` or a lambda whose
/// body calls `disable()` on its parameter.
fn disables(arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    if arg.kind() == METHOD_REF {
        return arg.last_token().is_some_and(|t| t.text() == b"disable");
    }
    if arg.kind() == LAMBDA_EXPR {
        let body = arg.children().last().map(unparen);
        return body.and_then(Call::of).is_some_and(|c| c.named("disable") && c.arg_count() == 0)
            || body.is_some_and(|b| {
                b.kind() == tx0_java::kind::BLOCK
                    && b.children().count() == 1
                    && b.first_child()
                        .and_then(tx0_syntax::SyntaxNode::first_child)
                        .and_then(Call::of)
                        .is_some_and(|c| c.named("disable"))
            });
    }
    false
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// Cross-site request forgery protection makes the browser prove that a state-changing
/// request comes from the application's own pages. Without it, any site the user visits
/// while signed in can submit forms to the application in the user's name, as the
/// browser adds the session cookie by itself. Turning it off is only safe for endpoints
/// that no browser session can reach, as APIs authenticated by a header token.
///
/// Reported for `csrf { disable() }`, `csrf { it.disable() }`, `.csrf().disable()` and
/// `csrf(AbstractHttpConfigurer::disable)` in files that import Spring Security.
pub(crate) struct CsrfDisabled(RuleInfo);

impl CsrfDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "csrf-protection-disabled",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-352", "owasp-a01"],
            "protection against cross-site request forgery is turned off",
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

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("csrf") || !Imports::of(cx).uses_package("org.springframework.security") {
            return;
        }
        for call in calls_named(cx, &["csrf"]) {
            let disabled = call.args().iter().any(|a| {
                let a = unparen(*a);
                a.kind() == CALLABLE_REF && a.last_token().is_some_and(|t| token_text(t) == "disable")
            }) || call.lambdas().iter().any(|l| disables_in(*l))
                || chained_disable(call.node);
            if disabled {
                cx.report(call.node, "CSRF protection is turned off")
                    .note("keep it on for endpoints that browsers reach with a session cookie")
                    .emit();
            }
        }
    }
}

/// Whether a configuration lambda calls `disable()` directly, on its receiver or parameter.
fn disables_in(lambda: SyntaxNode<'_>) -> bool {
    statements(lambda).into_iter().any(|s| {
        Call::of(unparen(s)).is_some_and(|c| {
            c.name() == Some("disable")
                && c.arg_count() == 0
                && c.receiver().is_none_or(|r| matches!(unparen(r).kind(), NAME_REF | THIS_EXPR))
        })
    })
}

/// Whether `csrf()` is followed by `.disable()`.
fn chained_disable(csrf: SyntaxNode<'_>) -> bool {
    let Some(dot) = csrf.parent().filter(|p| p.kind() == DOT_EXPR) else { return false };
    dot.first_child().is_some_and(|f| f.id() == csrf.id())
        && dot.last_token().is_some_and(|t| token_text(t) == "disable")
        && dot.parent().is_some_and(|c| c.kind() == CALL_EXPR)
}

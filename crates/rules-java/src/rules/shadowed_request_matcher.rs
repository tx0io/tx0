use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// Spring Security checks request matchers in order and uses the first that matches. After
/// `anyRequest()` or a matcher for `/**`, later matchers are never reached, and the access
/// rules they carry do not protect anything.
///
/// Reported is a call of `antMatchers`, `mvcMatchers`, `requestMatchers`, `regexMatchers`
/// or `anyRequest` on a chain that already passed `anyRequest()` or a matcher of `/**`.
pub(crate) struct ShadowedRequestMatcher(RuleInfo);

impl ShadowedRequestMatcher {
    pub(crate) fn new() -> Self {
        Self(info(
            "shadowed-request-matcher",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-284"],
            "a security configuration matches every request before more specific rules, so those rules never apply",
        ))
    }
}

impl Default for ShadowedRequestMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShadowedRequestMatcher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let matchers = ["antMatchers", "mvcMatchers", "requestMatchers", "regexMatchers", "anyRequest"];
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &matchers) {
            let mut current = call.receiver.map(unparen);
            let mut shadowed = false;
            while let Some(expr) = current {
                let Some(inner) = Call::of(expr) else { break };
                let catch_all = inner.named("anyRequest")
                    || (matchers.iter().any(|m| inner.named(m))
                        && inner.arg_count() == 1
                        && inner.arguments().next().is_some_and(|a| a.text() == b"\"/**\""));
                if catch_all {
                    shadowed = true;
                    break;
                }
                current = inner.receiver.map(unparen);
            }
            if shadowed {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "an earlier matcher already takes every request").emit();
        }
    }
}

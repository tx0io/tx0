use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{LAMBDA_EXPR, NAME, NAME_REF, PARAM};
use tx0_rule::{Context, Rule};

use crate::syntax::{calls_named, unparen};

use super::info;

/// A projection that returns its argument adds an iterator and nothing else. It can be
/// removed; where it hides the type of the source on purpose, `AsEnumerable()` says so.
pub(crate) struct IdentitySelect(RuleInfo);

impl IdentitySelect {
    pub(crate) fn new() -> Self {
        Self(info(
            "identity-select",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`Select(x => x)` returns every element unchanged",
        ))
    }
}

impl Default for IdentitySelect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdentitySelect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Select"]) {
            let Some(lambda) = call.arguments().next().filter(|a| a.kind() == LAMBDA_EXPR) else { continue };
            if call.arg_count() != 1 {
                continue;
            }
            let Some(param) = lambda.child(PARAM).and_then(|p| p.child(NAME)) else { continue };
            let Some(result) = lambda.children().last().map(unparen) else { continue };
            if result.kind() == NAME_REF && result.text() == param.text() {
                cx.report(call.node, "this `Select` returns each element unchanged").emit();
            }
        }
    }
}

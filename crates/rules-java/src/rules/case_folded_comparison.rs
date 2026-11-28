use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `a.toLowerCase().equals(b.toLowerCase())` creates two new strings to compare them,
/// and depends on the default locale; `a.equalsIgnoreCase(b)` compares without copies and
/// without the locale.
///
/// Reported is `equals` between two calls of `toLowerCase()` or two of `toUpperCase()`
/// without arguments.
pub(crate) struct CaseFoldedComparison(RuleInfo);

impl CaseFoldedComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-folded-comparison",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "two strings are compared after changing their case, where equalsIgnoreCase does it directly",
        ))
    }
}

impl Default for CaseFoldedComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseFoldedComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["equals"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["equals"]) {
            let Some(arg) = call.arguments().next().filter(|_| call.arg_count() == 1) else { continue };
            let Some(receiver) = call.receiver else { continue };
            let case = |e| {
                Call::of(unparen(e))
                    .filter(|c| c.arg_count() == 0 && (c.named("toLowerCase") || c.named("toUpperCase")))
                    .map(|c| c.name.text())
            };
            if let (Some(a), Some(b)) = (case(receiver), case(arg))
                && a == b
            {
                found.push((
                    node,
                    "both strings are copied to change case; `equalsIgnoreCase` compares directly",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

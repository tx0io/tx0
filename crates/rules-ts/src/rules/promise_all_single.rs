use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARRAY_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `Promise.all([load()])` combines a single promise, which waits for nothing more than
/// `load()` alone but wraps the result in an array; `Promise.race` and `Promise.any` of one
/// promise are that promise with a detour.
///
/// Reported are calls of `all`, `allSettled`, `race` and `any` on the global `Promise` with
/// an array literal of exactly one element that is not a spread.
pub(crate) struct PromiseAllSingle(RuleInfo);

impl PromiseAllSingle {
    pub(crate) fn new() -> Self {
        Self(info(
            "promise-all-single",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`Promise.all` or a sibling combines a list of only one promise",
        ))
    }
}

impl Default for PromiseAllSingle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PromiseAllSingle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&[
            "all",
            "allSettled",
            "race",
            "any",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["all", "allSettled", "race", "any"]) {
            if calls::receiver(call).is_none_or(|r| scopes.global(r) != Some("Promise")) {
                continue;
            }
            let Some(list) =
                calls::args(call).first().map(|a| unparen(*a)).filter(|a| a.kind() == ARRAY_EXPR)
            else {
                continue;
            };
            let mut elements = list.children();
            if let (Some(only), None) = (elements.next(), elements.next())
                && only.kind() != SPREAD_ELEMENT
                && crate::syntax::holes(list).is_empty()
            {
                cx.report(list, "this list holds a single promise; use it directly").emit();
            }
        }
    }
}

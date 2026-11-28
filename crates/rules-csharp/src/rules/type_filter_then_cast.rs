use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{IS_EXPR, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, calls_named, unparen};

use super::info;

/// `items.Where(x => x is Button).Cast<Button>()` tests each element's type twice.
/// `items.OfType<Button>()` filters and casts once.
pub(crate) struct TypeFilterThenCast(RuleInfo);

impl TypeFilterThenCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-filter-then-cast",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "elements are filtered with `x is T` and then cast with `Cast<T>()`, which `OfType<T>()` does in one step",
        ))
    }
}

impl Default for TypeFilterThenCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeFilterThenCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Cast"]) {
            let Some(inner) = call.receiver.map(unparen).and_then(Call::of) else { continue };
            if !inner.named("Where") {
                continue;
            }
            let tests_type = inner
                .arguments()
                .next()
                .filter(|a| a.kind() == LAMBDA_EXPR)
                .and_then(|l| l.children().last())
                .is_some_and(|b| unparen(b).kind() == IS_EXPR);
            if tests_type {
                cx.report(call.node, "`Where(x => x is T).Cast<T>()` is `OfType<T>()`").emit();
            }
        }
    }
}

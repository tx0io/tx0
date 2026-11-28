use crate::syntax::{Call, calls_named, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `query.ToList().Where(...)` and `query.AsEnumerable().Where(...)` load every row first and
/// filter afterwards. On an Entity Framework query, putting `Where` before `ToList` lets the
/// database filter. On in-memory collections the order does not matter much, which the rule
/// cannot tell apart, so it is strict.
pub(crate) struct FilterAfterMaterializing(RuleInfo);

impl FilterAfterMaterializing {
    pub(crate) fn new() -> Self {
        Self(info(
            "filter-after-materializing",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a query is turned into a list or enumerable and then filtered, so the filter runs in memory and not in the database",
        ))
    }
}

impl Default for FilterAfterMaterializing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FilterAfterMaterializing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Where", "OrderBy", "OrderByDescending", "Select", "Skip", "Take"]) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let Some(inner) = Call::of(receiver) else { continue };
            if (inner.named("ToList") || inner.named("ToArray") || inner.named("AsEnumerable"))
                && inner.arg_count() == 0
            {
                let first = String::from_utf8_lossy(inner.name.text()).into_owned();
                let then = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`{then}` runs after `{first}`, in memory")).emit();
            }
        }
    }
}

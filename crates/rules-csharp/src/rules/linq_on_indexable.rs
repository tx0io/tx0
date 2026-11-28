use crate::syntax::calls_named;
use crate::types::type_of;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// On a variable declared as a list or array, `items[0]`, `items[^1]` and `items[i]` reach
/// the element directly, while the LINQ methods go through an interface check first. The
/// variants that take a condition or a default are left alone.
pub(crate) struct LinqOnIndexable(RuleInfo);

impl LinqOnIndexable {
    pub(crate) fn new() -> Self {
        Self(info(
            "linq-on-indexable",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`First()`, `Last()` or `ElementAt()` is called on a list or array, where indexing says the same",
        ))
    }
}

impl Default for LinqOnIndexable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LinqOnIndexable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["First", "Last", "ElementAt"]) {
            let Some(receiver) = call.receiver else { continue };
            let expected = usize::from(call.named("ElementAt"));
            if call.arg_count() != expected {
                continue;
            }
            let Some(ty) = type_of(receiver) else { continue };
            if ty.ends_with(']')
                || ty.starts_with("List<")
                || ty.starts_with("IList<")
                || ty.starts_with("IReadOnlyList<")
            {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`{name}` on a `{ty}`, which an index reaches directly")).emit();
            }
        }
    }
}

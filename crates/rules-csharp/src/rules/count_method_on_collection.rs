use crate::syntax::calls_named;
use crate::types::type_of;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The LINQ method `Count()` checks for a known size at run time and falls back to counting.
/// On a variable declared as a list, array, set or dictionary, the `Count` or `Length`
/// property gives the size directly and says that no enumeration happens.
pub(crate) struct CountMethodOnCollection(RuleInfo);

impl CountMethodOnCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "count-method-on-collection",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`Count()` is called on a list, array or other collection that knows its size",
        ))
    }
}

impl Default for CountMethodOnCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CountMethodOnCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Count", "LongCount"]) {
            let Some(receiver) = call.receiver else { continue };
            if call.arg_count() != 0 {
                continue;
            }
            let Some(ty) = type_of(receiver) else { continue };
            let property = if ty.ends_with(']') {
                "Length"
            } else if [
                "List<",
                "HashSet<",
                "Dictionary<",
                "IList<",
                "ICollection<",
                "IReadOnlyList<",
                "IReadOnlyCollection<",
                "Queue<",
                "Stack<",
            ]
            .iter()
            .any(|p| ty.starts_with(p))
            {
                "Count"
            } else {
                continue;
            };
            cx.report(
                call.node,
                format!("`Count()` on a `{ty}`; the `{property}` property gives the size directly"),
            )
            .emit();
        }
    }
}

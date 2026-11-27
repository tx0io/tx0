use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{CALL_EXPR, LIST_COMP};
use tx0_rule::{Context, Rule, replace};

use crate::calls::{builtin_callee, only_argument};
use crate::scope::Scopes;

use super::info;

/// `any([pred(x) for x in items])` computes every item into a list first, so it can neither
/// stop at the first answer nor save the memory. Without the brackets the generator stops as
/// soon as the result is known. The fix removes the brackets; it is unsafe, because items
/// after the deciding one are then no longer computed, which matters if computing them has
/// effects.
pub(crate) struct EagerAnyAll(RuleInfo);

impl EagerAnyAll {
    pub(crate) fn new() -> Self {
        Self(info(
            "eager-any-all",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`any` or `all` is given a list comprehension, which is built in full before the test",
        ))
    }
}

impl Default for EagerAnyAll {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EagerAnyAll {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(arg) = only_argument(call).filter(|a| a.kind() == LIST_COMP) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = builtin_callee(scopes, call).filter(|n| *n == "any" || *n == "all") else {
                continue;
            };
            let text = cx.text_of(arg);
            let inner = text.get(1..text.len().saturating_sub(1)).unwrap_or("").to_owned();
            cx.report(arg, format!("`{name}` builds this whole list before it tests the first item"))
                .fix(Applicability::Unsafe, "pass a generator instead", vec![replace(arg, inner)])
                .emit();
        }
    }
}

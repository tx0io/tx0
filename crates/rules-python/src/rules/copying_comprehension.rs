use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{ASYNC_KW, COMP_FOR, COMP_IF, LIST_COMP, NAME, SET_COMP};
use tx0_rule::{Context, Rule, replace};

use crate::syntax::one_line;

use super::info;

/// `[x for x in items]` builds a list of the items as they are; `list(items)` says the same
/// in fewer words and runs faster. Comprehensions with a condition, more than one `for`, an
/// `async for` or a changed item are not affected. The fix writes the call; it is unsafe,
/// since `list` or `set` may be bound to something else where the fix lands.
pub(crate) struct CopyingComprehension(RuleInfo);

impl CopyingComprehension {
    pub(crate) fn new() -> Self {
        Self(info(
            "copying-comprehension",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a list or set comprehension only copies the items of an iterable",
        ))
    }
}

impl Default for CopyingComprehension {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CopyingComprehension {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [LIST_COMP, SET_COMP] {
            for comp in cx.nodes_of(kind) {
                let parts: Vec<_> = comp.children().collect();
                let [item, clause] = parts.as_slice() else { continue };
                if clause.kind() != COMP_FOR
                    || clause.child_token(ASYNC_KW).is_some()
                    || comp.child(COMP_IF).is_some()
                {
                    continue;
                }
                let mut inner = clause.children();
                let (Some(target), Some(iterable)) = (inner.next(), inner.next()) else { continue };
                if item.kind() != NAME || target.kind() != NAME || item.text() != target.text() {
                    continue;
                }
                let call = if kind == LIST_COMP { "list" } else { "set" };
                let fixed = format!("{call}({})", one_line(cx, iterable));
                cx.report(
                    comp,
                    format!("this comprehension only copies its iterable; `{fixed}` says the same"),
                )
                .fix(Applicability::Unsafe, format!("write `{fixed}`"), vec![replace(comp, fixed.clone())])
                .emit();
            }
        }
    }
}

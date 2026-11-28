use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{NAME, RETURN_STMT, THIS_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_supertype, is_method, owner_type};
use crate::syntax::{is_body, unparen};

/// `iterator()` of an `Iterable` that returns `this` hands every caller the same iterator:
/// the second loop over the object starts where the first one stopped, usually at the end,
/// and two loops at once take elements from each other. Each call is meant to return a
/// fresh iterator.
///
/// Reported in classes that implement `Iterable` and `Iterator` themselves.
pub(crate) struct SharedIteratorState(RuleInfo);

impl SharedIteratorState {
    pub(crate) fn new() -> Self {
        Self(info(
            "shared-iterator-state",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "each call of `iterator()` hands out the same object, so all loops share one position",
        ))
    }
}

impl Default for SharedIteratorState {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SharedIteratorState {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(value) = ret.first_child().map(unparen) else { continue };
            if value.kind() != THIS_EXPR || value.first_child().is_some() {
                continue;
            }
            let method = ret.ancestors().take_while(|a| !is_body(*a)).last();
            let Some(method) = method.filter(|m| is_method(*m, "iterator", 0)) else { continue };
            let Some(class) = owner_type(method) else { continue };
            if !has_supertype(class, "Iterable") || !has_supertype(class, "Iterator") {
                continue;
            }
            let Some(name) = method.child(NAME) else { continue };
            cx.report(ret, "`iterator()` returns the object itself")
                .label(name, "every call shares this iterator's position")
                .note("return a new iterator on each call")
                .emit();
        }
    }
}

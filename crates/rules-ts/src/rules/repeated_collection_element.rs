use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARRAY_EXPR, NEW_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, callee, constant, recovered, unparen};

/// `new Set(["read", "write", "read"])`: a set keeps each value once, so a literal listed
/// twice in its initial values is dropped. It is usually a copy-paste slip that hides a
/// value that was meant instead.
///
/// The constructor must be the global `Set` or `WeakSet`, and the duplicates literals of
/// the same value.
pub(crate) struct RepeatedCollectionElement(RuleInfo);

impl RepeatedCollectionElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-collection-element",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the initial values of a `Set` list the same literal twice",
        ))
    }
}

impl Default for RepeatedCollectionElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedCollectionElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(array) = arguments(new).first().map(|a| unparen(*a)).filter(|a| a.kind() == ARRAY_EXPR)
            else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !matches!(callee(new).and_then(|c| scopes.global(c)), Some("Set" | "WeakSet")) {
                continue;
            }
            let mut seen = Vec::new();
            for element in array.children() {
                let Some(value) = constant(element) else { continue };
                if seen.contains(&value) {
                    if !recovered(element) {
                        cx.report(element, format!("`{}` is already in this set", cx.text_of(element)))
                            .emit();
                    }
                } else {
                    seen.push(value);
                }
            }
        }
    }
}

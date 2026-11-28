use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A fragment's view is destroyed and recreated while the fragment lives on. Observing
/// `LiveData` with `this` in `onCreateView` or `onViewCreated` keeps the old observer when a
/// new view is made, so updates arrive twice or touch a destroyed view. The fragment
/// documentation uses `viewLifecycleOwner` for observers of the view.
pub(crate) struct FragmentLifecycleOwner(RuleInfo);

impl FragmentLifecycleOwner {
    pub(crate) fn new() -> Self {
        Self(info(
            "fragment-view-observed-with-fragment",
            Tier::Recommended,
            Level::Warning,
            &["bug", "android"],
            "a fragment observes data for its view with itself as the lifecycle owner, which outlives the view",
        ))
    }
}

impl Default for FragmentLifecycleOwner {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FragmentLifecycleOwner {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !matches!(name_of(decl), Some("onCreateView" | "onViewCreated" | "onActivityCreated")) {
                continue;
            }
            let fragment = enclosing_class(decl)
                .is_some_and(|c| c.child(SUPERTYPE_LIST).is_some_and(|s| text(s).contains("Fragment")));
            if !fragment {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            for node in body.descendants() {
                let Some(call) = Call::of(node) else { continue };
                if call.name() != Some("observe") || call.arg_count() < 1 {
                    continue;
                }
                let Some(owner) = call.arg(0, "owner") else { continue };
                if unparen(owner).kind() != THIS_EXPR || unparen(owner).child_token(AT).is_some() {
                    continue;
                }
                cx.report(owner, "observing with the fragment as owner outlives its view")
                    .note("pass `viewLifecycleOwner`")
                    .emit();
            }
        }
    }
}

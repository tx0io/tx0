use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `inflater.inflate(R.layout.row, null)` builds the view without knowing its parent, so the
/// `layout_width`, `layout_height` and margins of the layout's root element are ignored.
/// Passing the parent with `attachToRoot = false` keeps them.
pub(crate) struct InflateWithoutParent(RuleInfo);

impl InflateWithoutParent {
    pub(crate) fn new() -> Self {
        Self(info(
            "inflate-without-parent",
            Tier::Strict,
            Level::Warning,
            &["android"],
            "a layout is inflated with `null` as parent, so the layout parameters of its root are dropped",
        ))
    }
}

impl Default for InflateWithoutParent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InflateWithoutParent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("inflate") || call.arg_count() != 2 {
                continue;
            }
            let args = call.args();
            let layout = args.first().is_some_and(|a| text(*a).contains("R.layout."));
            if !layout || !args.get(1).is_some_and(|a| is_literal(*a, &[NULL_KW])) {
                continue;
            }
            cx.report(
                args[1],
                "the layout is inflated without its parent, so its root layout parameters are lost",
            )
            .note("pass the parent and `false` for `attachToRoot`")
            .emit();
        }
    }
}

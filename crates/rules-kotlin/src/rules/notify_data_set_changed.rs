use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `notifyDataSetChanged()` makes a `RecyclerView` rebind and redraw every visible item and
/// drops its animations. The specific calls, such as `notifyItemInserted`, or `DiffUtil` and
/// `ListAdapter`, update only what changed.
pub(crate) struct NotifyDataSetChanged(RuleInfo);

impl NotifyDataSetChanged {
    pub(crate) fn new() -> Self {
        Self(info(
            "notify-data-set-changed",
            Tier::Strict,
            Level::Warning,
            &["performance", "android"],
            "a list adapter reports that all of its data changed",
        ))
    }
}

impl Default for NotifyDataSetChanged {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotifyDataSetChanged {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("notifyDataSetChanged") || call.arg_count() != 0 {
                continue;
            }
            cx.report(call.callee, "every item is rebound, though only some may have changed")
                .note("report the specific changes, or use `DiffUtil`")
                .emit();
        }
    }
}

use crate::syntax::calls_named;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `map.Keys.Contains(k)` may go through LINQ on the key collection; `map.ContainsKey(k)`
/// is the direct lookup. For values, `ContainsValue` avoids the same detour.
pub(crate) struct KeysContains(RuleInfo);

impl KeysContains {
    pub(crate) fn new() -> Self {
        Self(info(
            "keys-contains",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`Keys.Contains` or `Values.Contains` is called on a dictionary, where `ContainsKey` or `ContainsValue` says it directly",
        ))
    }
}

impl Default for KeysContains {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeysContains {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Contains"]) {
            let Some(receiver) = call.receiver else { continue };
            let text = receiver.text();
            let better = if text.ends_with(b".Keys") {
                "ContainsKey"
            } else if text.ends_with(b".Values") {
                "ContainsValue"
            } else {
                continue;
            };
            if call.arg_count() == 1 {
                cx.report(call.node, format!("this lookup reads better as `{better}`")).emit();
            }
        }
    }
}

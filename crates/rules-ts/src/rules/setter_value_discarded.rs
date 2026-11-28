use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BLOCK, RETURN_STMT, SET_ACCESSOR};

use super::info;
use crate::syntax::{in_nested_function, recovered};

/// `set name(value) { return this._name = value; }`: whatever a setter returns is thrown
/// away, since an assignment evaluates to the value assigned. A `return` with a value in a
/// setter suggests the author expected it to be used.
pub(crate) struct SetterValueDiscarded(RuleInfo);

impl SetterValueDiscarded {
    pub(crate) fn new() -> Self {
        Self(info(
            "setter-value-discarded",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value returned from a setter is discarded by every assignment",
        ))
    }
}

impl Default for SetterValueDiscarded {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SetterValueDiscarded {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SET_ACCESSOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for setter in cx.nodes_of(SET_ACCESSOR) {
            let Some(body) = setter.child(BLOCK) else { continue };
            for ret in body.descendants().filter(|n| n.kind() == RETURN_STMT) {
                if ret.first_child().is_none() || in_nested_function(ret, body) || recovered(ret) {
                    continue;
                }
                cx.report(ret, "the value returned from a setter is ignored").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{DEFAULT_CLAUSE, SWITCH_STMT};

use super::{info, shape};

/// A switch without a `default` clause silently does nothing for a value none of its cases
/// expects, and a reader cannot tell whether that was intended. A `default` that throws or
/// says why nothing is done makes the choice visible.
///
/// TypeScript can check that a switch over a union covers every member, which this rule
/// cannot see, so it is a strict rule.
pub(crate) struct SwitchWithoutDefault(RuleInfo);

impl SwitchWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-without-default",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a switch handles only listed cases and none for other values",
        ))
    }
}

impl Default for SwitchWithoutDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchWithoutDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for switch in cx.nodes_of(SWITCH_STMT) {
            if switch.child(DEFAULT_CLAUSE).is_some() {
                continue;
            }
            let Some(keyword) = switch.first_token() else { continue };
            cx.report_span(
                shape::span_of(keyword),
                crate::symbol(switch),
                "this switch has no `default` clause",
            )
            .emit();
        }
    }
}

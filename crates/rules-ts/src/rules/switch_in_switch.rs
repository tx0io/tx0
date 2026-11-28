use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::SWITCH_STMT;

use super::{info, shape};

/// A switch inside a case of another switch makes two levels of cases to keep apart, and
/// a `break` in the inner one is easily taken to leave the outer one. Moving the inner
/// switch into a function of its own keeps each readable.
///
/// The inner switch is reported when it is in the same function as the outer one; a
/// switch in a callback inside a case is left alone.
pub(crate) struct SwitchInSwitch(RuleInfo);

impl SwitchInSwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-in-switch",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a switch is inside a case of another switch",
        ))
    }
}

impl Default for SwitchInSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchInSwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for switch in cx.nodes_of(SWITCH_STMT) {
            let nested =
                switch.ancestors().take_while(|a| !shape::is_function(*a)).any(|a| a.kind() == SWITCH_STMT);
            if !nested {
                continue;
            }
            let Some(keyword) = switch.first_token() else { continue };
            cx.report_span(
                shape::span_of(keyword),
                crate::symbol(switch),
                "this switch is nested in a case of another",
            )
            .emit();
        }
    }
}

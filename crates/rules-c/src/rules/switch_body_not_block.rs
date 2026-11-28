use tx0_c::kind::{COMPOUND_STMT, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `switch (x) case 1: f();`: without braces, the `switch` holds exactly one statement,
/// and anything added after it runs for every value.
pub(crate) struct SwitchBodyNotBlock(RuleInfo);

impl SwitchBodyNotBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-body-not-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the body of a `switch` is a single statement rather than a block",
        ))
    }
}

impl Default for SwitchBodyNotBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchBodyNotBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(SWITCH_STMT).collect();
        for switch in found {
            let Some(body) = switch.children().last() else { continue };
            if switch.children().count() < 2
                || body.kind() == COMPOUND_STMT
                || crate::syntax::recovered(switch)
            {
                continue;
            }
            cx.report(body, "the body of this `switch` is not a block").emit();
        }
    }
}

use tx0_c::kind::SWITCH_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A `switch` inside another one doubles the paths through a few lines, and its `break`s
/// leave only the inner one; a function for the inner decision is easier to read.
pub(crate) struct NestedSwitch(RuleInfo);

impl NestedSwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-switch",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a `switch` stands inside a `case` of another `switch`",
        ))
    }
}

impl Default for NestedSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedSwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(SWITCH_STMT)
            .filter(|s| {
                s.ancestors()
                    .take_while(|a| a.kind() != tx0_c::kind::FUNCTION_DEF)
                    .any(|a| a.kind() == SWITCH_STMT)
            })
            .collect();
        for switch in found {
            let Some(keyword) = switch.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(switch),
                "this `switch` is nested in another `switch`",
            )
            .emit();
        }
    }
}

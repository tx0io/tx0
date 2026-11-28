use tx0_c::kind::{CASE_LABEL, SWITCH_STMT};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info_with;

/// A switch with very many cases is long to read and often grows into a list of special
/// cases that a table or a function per case would hold better. `case` labels of the
/// switch itself are counted, not those of switches nested in it. The maximum is the
/// parameter `max`, 50 by default.
pub(crate) struct SwitchCaseCount(RuleInfo);

impl SwitchCaseCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "switch-case-count",
            Tier::Strict,
            &["maintainability"],
            "a `switch` has more cases than the configured maximum",
            &[("max", 50, "the most `case` labels a switch may have")],
        ))
    }
}

impl Default for SwitchCaseCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchCaseCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for switch in cx.nodes_of(SWITCH_STMT) {
            let Some(body) = switch.children().last() else { continue };
            let count = body
                .descendants()
                .filter(|n| n.kind() == CASE_LABEL)
                .filter(|n| n.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(switch))
                .count();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some(keyword) = switch.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(switch),
                format!("this `switch` has {count} cases, more than {max}"),
            )
            .note("a table, or a function per group of cases, keeps it readable")
            .emit();
        }
    }
}

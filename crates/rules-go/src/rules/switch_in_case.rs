use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CASE_CLAUSE, FUNC_LIT, SWITCH_STMT, TYPE_SWITCH_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// A switch in a case of another switch makes the reader track two sets of cases at once,
/// and a `break` in the inner one leaves only the inner switch. Moving the inner switch
/// into a function with a name says what it decides.
///
/// Expression and type switches are checked; a switch inside a function literal in a case
/// is not nested in this sense.
pub(crate) struct SwitchInCase(RuleInfo);

impl SwitchInCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-in-case",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a switch is written inside a case of another switch",
        ))
    }
}

impl Default for SwitchInCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchInCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [SWITCH_STMT, TYPE_SWITCH_STMT] {
            for switch in cx.nodes_of(kind) {
                let nested =
                    switch.ancestors().take_while(|a| a.kind() != FUNC_LIT).any(|a| a.kind() == CASE_CLAUSE);
                if !nested {
                    continue;
                }
                let Some(keyword) = switch.first_token() else { continue };
                let range = keyword.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(switch),
                    "this switch is nested in a case of another switch",
                )
                .note("move the inner switch into a function")
                .emit();
            }
        }
    }
}

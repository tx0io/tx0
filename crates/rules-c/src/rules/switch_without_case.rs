use tx0_c::kind::{CASE_LABEL, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `switch (op) { default: run(); }`: without a `case`, every value goes to the same
/// place, and the `switch` is a block that only looks like a decision.
pub(crate) struct SwitchWithoutCase(RuleInfo);

impl SwitchWithoutCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-without-case",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `switch` has no `case` label, so it selects nothing",
        ))
    }
}

impl Default for SwitchWithoutCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchWithoutCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(SWITCH_STMT).collect();
        for switch in found {
            let Some(body) = switch.children().last() else { continue };
            if crate::syntax::has_directive(body) || switch.children().count() < 2 {
                continue;
            }
            let cases = body.descendants().any(|n| n.kind() == CASE_LABEL);
            // Macros may stand for `case` labels.
            let macros = body.descendants().any(|n| {
                [tx0_c::kind::MACRO_STMT, tx0_c::kind::MACRO_INVOCATION, tx0_c::kind::CALL_EXPR]
                    .contains(&n.kind())
                    && n.first_token().is_some_and(|t| !t.text().iter().any(u8::is_ascii_lowercase))
            });
            if cases || macros {
                continue;
            }
            let Some(keyword) = switch.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(switch),
                "this `switch` has no `case` label",
            )
            .emit();
        }
    }
}

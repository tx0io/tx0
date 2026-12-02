use tx0_c::kind::{CASE_LABEL, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::has_directive;

/// `switch (kind) { case LEAF: return 1; }`: a switch with one case, with or without a
/// `default`, is an `if` or an `if`-`else` written at more length, and the `break` it
/// needs can be forgotten. A switch with a macro used as a statement without `;` in its body
/// is left alone, since the macro may expand to more labels.
pub(crate) struct SingleCaseSwitch(RuleInfo);

impl SingleCaseSwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-case-switch",
            Tier::All,
            Level::Warning,
            &["style"],
            "a `switch` has a single `case`, which an `if` says more plainly",
        ))
    }
}

impl Default for SingleCaseSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleCaseSwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for switch in cx.nodes_of(SWITCH_STMT) {
            let Some(body) = switch.children().last() else { continue };
            // A macro used as a statement without `;` may expand to more `case` labels.
            let macro_cases = body.descendants().any(|n| {
                n.kind() == tx0_c::kind::MACRO_STMT
                    && n.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(switch)
            });
            if has_directive(body) || macro_cases {
                continue;
            }
            let cases = body
                .descendants()
                .filter(|n| n.kind() == CASE_LABEL)
                .filter(|n| n.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(switch))
                .count();
            if cases != 1 {
                continue;
            }
            let Some(keyword) = switch.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(switch),
                "this `switch` has a single `case`",
            )
            .note("an `if` says the same more plainly")
            .emit();
        }
    }
}

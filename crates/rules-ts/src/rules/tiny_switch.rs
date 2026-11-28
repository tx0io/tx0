use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CASE_CLAUSE, DEFAULT_CLAUSE, SWITCH_STMT};

use super::{info, shape};

/// A switch with only one or two clauses is an `if` statement, or an `if` and `else`, with
/// more ceremony: the `break` and the clause labels add nothing.
///
/// Each `case` label counts as a clause, also when several share one body, and so does
/// the `default` clause.
pub(crate) struct TinySwitch(RuleInfo);

impl TinySwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "tiny-switch",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a switch has fewer than three clauses",
        ))
    }
}

impl Default for TinySwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TinySwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for switch in cx.nodes_of(SWITCH_STMT) {
            let clauses =
                switch.children().filter(|c| c.kind() == CASE_CLAUSE || c.kind() == DEFAULT_CLAUSE).count();
            if clauses >= 3 {
                continue;
            }
            let Some(keyword) = switch.first_token() else { continue };
            let message = format!(
                "this switch has {} clause{}; an `if` says the same more simply",
                ["no", "one", "two"][clauses],
                if clauses == 1 { "" } else { "s" }
            );
            cx.report_span(shape::span_of(keyword), crate::symbol(switch), message).emit();
        }
    }
}

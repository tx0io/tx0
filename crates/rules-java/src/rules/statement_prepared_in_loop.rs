use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;
use crate::syntax::in_loop;

/// `connection.prepareStatement(sql)` inside a loop sends the statement to the database to
/// be parsed and planned on every pass. Preparing it once before the loop and only setting
/// its parameters inside is what prepared statements are for.
///
/// Reported is `prepareStatement` or `prepareCall` inside a loop of the same body.
pub(crate) struct StatementPreparedInLoop(RuleInfo);

impl StatementPreparedInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-statement-preparation",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a JDBC statement is prepared again on every pass of a loop",
        ))
    }
}

impl Default for StatementPreparedInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StatementPreparedInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["prepareStatement", "prepareCall"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["prepareStatement", "prepareCall"]) {
            if call.receiver.is_some() && call.arg_count() >= 1 && in_loop(node) {
                found.push((node, "the statement is prepared again on every pass of the loop"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

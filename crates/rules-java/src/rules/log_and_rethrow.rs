use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CATCH_CLAUSE, PARAM, THROW_STMT};

use crate::syntax::{Call, unparen};

/// A handler that logs an exception and rethrows it leaves the decision to the caller,
/// which usually logs it again: the same failure appears several times in the log, with
/// the same stack trace. Either handling it here or passing it on, not both, keeps one
/// entry per failure.
///
/// Reported is a `catch` block that passes the caught exception to a method of a receiver
/// named like a logger and then throws the same exception.
pub(crate) struct LogAndRethrow(RuleInfo);

impl LogAndRethrow {
    pub(crate) fn new() -> Self {
        Self(info(
            "log-and-rethrow",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a caught exception is logged and then thrown again, so it is logged twice or more",
        ))
    }
}

impl Default for LogAndRethrow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LogAndRethrow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(name) = clause.child(PARAM).and_then(|p| crate::decl::name(p)) else { continue };
            let Some(block) = clause.child(tx0_java::kind::BLOCK) else { continue };
            let logs = block.descendants().filter_map(Call::of).any(|call| {
                let receiver = call.receiver.map(|r| r.text().to_ascii_lowercase()).unwrap_or_default();
                (receiver == b"log" || receiver.ends_with(b"logger"))
                    && call.arguments().any(|a| a.text() == name)
            });
            let rethrow = block.children().find(|s| {
                s.kind() == THROW_STMT && s.first_child().map(unparen).is_some_and(|e| e.text() == name)
            });
            if logs && let Some(rethrow) = rethrow {
                found.push((
                    rethrow,
                    "this exception was just logged and is thrown again, so it is logged twice",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

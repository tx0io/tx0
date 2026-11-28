use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::COMMIT_STMT;

use super::info;
use crate::flow::in_loop;

/// A `COMMIT` inside a loop commits once per row: each commit forces a log write, so the
/// loop runs far slower than one transaction, a failure halfway leaves half the work done,
/// and in Oracle an open cursor over the changed table can fail with "snapshot too old".
pub(crate) struct CommitInLoop(RuleInfo);

impl CommitInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "commit-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a transaction is committed inside a loop",
        ))
    }
}

impl Default for CommitInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommitInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for commit in cx.nodes_of(COMMIT_STMT) {
            if in_loop(commit) {
                super::report(cx, commit, "this `COMMIT` runs once per iteration of the loop").emit();
            }
        }
    }
}

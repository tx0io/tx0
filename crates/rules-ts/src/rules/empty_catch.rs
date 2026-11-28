use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BLOCK, CATCH_CLAUSE};

use super::info;
use crate::syntax::{contains_comment, recovered, statements};

/// `try { save(); } catch (e) {}`: an empty `catch` swallows every error of the `try`
/// block, including the ones nobody expected, and the program goes on as if nothing had
/// happened.
///
/// A comment inside the block, saying why the error does not matter, marks the silence as
/// deliberate and keeps the rule quiet.
pub(crate) struct EmptyCatch(RuleInfo);

impl EmptyCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell", "cwe-390"],
            "a `catch` block ignores the error without saying why",
        ))
    }
}

impl Default for EmptyCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(block) = clause.child(BLOCK) else { continue };
            if statements(block).next().is_some() || contains_comment(block) || recovered(clause) {
                continue;
            }
            cx.report(block, "this `catch` block ignores the error")
                .note("handle the error, or say in a comment why it can be ignored")
                .emit();
        }
    }
}

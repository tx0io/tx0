use tx0_cpp::kind::{CATCH_CLAUSE, COMPOUND_STMT};

use crate::cxx::empty_block;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `catch (...) {}` swallows the exception: the failure is neither handled, logged nor passed
/// on. A handler that is empty on purpose says why in a comment, which the rule accepts.
pub(crate) struct EmptyCatch(RuleInfo);

impl EmptyCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an exception handler has an empty body and no comment, so the error disappears without a trace",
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

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("catch") {
            return;
        }
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(block) = clause.child(COMPOUND_STMT) else { continue };
            if !empty_block(block) {
                continue;
            }
            cx.report(clause, "this handler ignores the exception without a word")
                .note("handle, log or rethrow the exception, or say in a comment why it is ignored")
                .emit();
        }
    }
}

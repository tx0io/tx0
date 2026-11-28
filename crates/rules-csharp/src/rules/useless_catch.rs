use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, CATCH_CLAUSE, CATCH_FILTER, THROW_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::report_token;

/// `catch (Exception) { throw; }` as the only handler catches and rethrows, which changes
/// nothing and makes the code harder to read. Clauses followed by broader ones, where the
/// rethrow keeps an exception away from the later handler, are left alone, and so are clauses
/// with a filter.
pub(crate) struct UselessCatch(RuleInfo);

impl UselessCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "useless-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `catch` clause only rethrows what it caught",
        ))
    }
}

impl Default for UselessCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UselessCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(block) = clause.child(BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            let [only] = statements.as_slice() else { continue };
            if only.kind() != THROW_STMT
                || only.first_child().is_some()
                || clause.child(CATCH_FILTER).is_some()
            {
                continue;
            }
            let later = clause.next_sibling().is_some_and(|n| n.kind() == CATCH_CLAUSE);
            if later {
                continue;
            }
            let Some(keyword) = clause.first_token() else { continue };
            report_token(cx, keyword, clause, "this `catch` only rethrows the exception")
                .note("remove it")
                .emit();
        }
    }
}

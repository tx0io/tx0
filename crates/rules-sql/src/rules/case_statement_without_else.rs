use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CASE_STMT, ELSE_CLAUSE};

use super::info;

/// A `CASE` statement without `ELSE` in PL/SQL, PL/pgSQL or MySQL raises an error ("case not
/// found") when no branch matches, unlike a `CASE` expression, which gives NULL. An `ELSE`
/// states what should happen then, even if it is nothing.
pub(crate) struct CaseStatementWithoutElse(RuleInfo);

impl CaseStatementWithoutElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-statement-without-else",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `CASE` statement has no `ELSE`, so an unmatched value raises an error",
        ))
    }
}

impl Default for CaseStatementWithoutElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseStatementWithoutElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for case in cx.nodes_of(CASE_STMT) {
            if case.child(ELSE_CLAUSE).is_none() {
                super::report(cx, case, "without `ELSE`, a value no branch matches raises an error").emit();
            }
        }
    }
}

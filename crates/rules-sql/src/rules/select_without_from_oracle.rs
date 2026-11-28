use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{FROM_CLAUSE, INTO_CLAUSE, QUERY_SPEC, SELECT_LIST};

use super::info;
use crate::syntax::dialect;

/// Oracle requires `FROM` in every query before version 23; `SELECT 1` without `FROM DUAL`
/// fails on the versions most systems run.
pub(crate) struct SelectWithoutFromOracle(RuleInfo);

impl SelectWithoutFromOracle {
    pub(crate) fn new() -> Self {
        Self(info(
            "select-without-from-oracle",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an Oracle query has no `FROM` clause, which versions before 23 reject",
        ))
    }
}

impl Default for SelectWithoutFromOracle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelectWithoutFromOracle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::PlSql {
            return;
        }
        for spec in cx.nodes_of(QUERY_SPEC) {
            if spec.child(FROM_CLAUSE).is_none()
                && spec.child(SELECT_LIST).is_some()
                && spec.child(INTO_CLAUSE).is_none()
                && !crate::syntax::has_error(spec)
            {
                super::report(cx, spec, "Oracle before 23 needs `FROM DUAL` here").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{DROP_STMT, EXISTS_KW};

use super::info;

/// `DROP TABLE t` fails when `t` does not exist, so a script that is run twice, or against
/// a database in another state, stops halfway. `DROP ... IF EXISTS` makes the script
/// repeatable.
pub(crate) struct DropWithoutIfExists(RuleInfo);

impl DropWithoutIfExists {
    pub(crate) fn new() -> Self {
        Self(info(
            "drop-without-if-exists",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an object is dropped without `IF EXISTS`",
        ))
    }
}

impl Default for DropWithoutIfExists {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DropWithoutIfExists {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::syntax::dialect(cx.tree().root()) == tx0_sql::Dialect::PlSql {
            return;
        }
        for drop in cx.nodes_of(DROP_STMT) {
            if drop.child_token(EXISTS_KW).is_none()
                && drop.parent().is_some_and(|p| p.kind() == tx0_sql::kind::SOURCE_FILE)
            {
                super::report(cx, drop, "this fails if the object does not exist; add `IF EXISTS`").emit();
            }
        }
    }
}

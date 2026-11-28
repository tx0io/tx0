use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::GENERIC_STMT;

use super::info;
use crate::syntax::dialect;

/// PostgreSQL rules rewrite queries before they run, in ways that surprise: a rule on
/// `INSERT` runs its action once per statement with the statement's expressions, not once
/// per row, so volatile defaults are evaluated twice. The PostgreSQL documentation points
/// to triggers for most uses.
pub(crate) struct RuleObject(RuleInfo);

impl RuleObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "rewrite-rule",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a PostgreSQL rewrite rule is created",
        ))
    }
}

impl Default for RuleObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RuleObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::Postgres {
            return;
        }
        for statement in cx.nodes_of(GENERIC_STMT) {
            let words: Vec<String> = statement
                .child_tokens()
                .take(4)
                .map(|t| String::from_utf8_lossy(t.text()).to_ascii_lowercase())
                .collect();
            let create_rule = words.first().is_some_and(|w| w == "create")
                && (words.get(1).is_some_and(|w| w == "rule")
                    || words.get(3).is_some_and(|w| w == "rule")
                        && words.get(2).is_some_and(|w| w == "replace"));
            if create_rule {
                super::report(cx, statement, "a rewrite rule; a trigger is usually clearer").emit();
            }
        }
    }
}

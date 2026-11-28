use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ASSIGNMENT, NAME_REF, SET_CLAUSE};

use super::info;
use crate::syntax::parts;

/// `UPDATE t SET a = 1, a = 2`: the same column is assigned twice in one `SET`.
/// PostgreSQL, SQL Server and SQLite reject it; MySQL applies both from left to right, so
/// the first assignment is lost. Either way one of them names the wrong column.
pub(crate) struct DuplicateSetColumn(RuleInfo);

impl DuplicateSetColumn {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-set-column",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `SET` clause assigns the same column twice",
        ))
    }
}

impl Default for DuplicateSetColumn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateSetColumn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(SET_CLAUSE) {
            let mut seen: Vec<Vec<String>> = Vec::new();
            for assignment in clause.children().filter(|c| c.kind() == ASSIGNMENT) {
                let Some(target) = assignment.first_child().filter(|t| t.kind() == NAME_REF) else {
                    continue;
                };
                // Elements of an array or JSON value, `f['a'] = ...`, are different targets.
                if assignment.child_token(tx0_sql::kind::L_BRACK).is_some() {
                    continue;
                }
                let name = parts(target);
                if seen.contains(&name) {
                    let text = String::from_utf8_lossy(target.text()).into_owned();
                    super::report(cx, target, format!("`{text}` is assigned more than once in this `SET`"))
                        .emit();
                } else {
                    seen.push(name);
                }
            }
        }
    }
}

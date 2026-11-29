use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CTE, WITH_CLAUSE};

use super::info;
use crate::syntax::{is_name_token, normalize};

/// Two common table expressions of one `WITH` share a name, which the database rejects, so
/// the query never runs. Names are compared without case and quotes.
pub(crate) struct DuplicateCteName(RuleInfo);

impl DuplicateCteName {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-cte-name",
            Tier::Default,
            Level::Error,
            &["bug"],
            "two common table expressions of one `WITH` clause have the same name",
        ))
    }
}

impl Default for DuplicateCteName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCteName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for with in cx.nodes_of(WITH_CLAUSE) {
            let mut seen: Vec<String> = Vec::new();
            for cte in with.children().filter(|c| c.kind() == CTE) {
                let Some(name) = cte.first_token().filter(|t| is_name_token(*t)).map(|t| normalize(t.text()))
                else {
                    continue;
                };
                if seen.contains(&name) {
                    super::report(cx, cte, format!("`{name}` is already defined in this `WITH`")).emit();
                } else {
                    seen.push(name);
                }
            }
        }
    }
}

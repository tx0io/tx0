use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ALIAS, SELECT_ITEM, SELECT_LIST};

use super::info;
use crate::scope::alias_name;

/// Two columns of a select list with the same alias: whoever reads the result by name gets
/// one of them, and a view or derived table with them is rejected.
pub(crate) struct DuplicateSelectAlias(RuleInfo);

impl DuplicateSelectAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-select-alias",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two columns of a select list have the same alias",
        ))
    }
}

impl Default for DuplicateSelectAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateSelectAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for list in cx.nodes_of(SELECT_LIST) {
            let mut seen: Vec<String> = Vec::new();
            for item in list.children().filter(|i| i.kind() == SELECT_ITEM) {
                let Some(alias) = item.child(ALIAS) else { continue };
                if alias.first_token().is_some_and(|t| t.kind() == tx0_sql::kind::VARIABLE) {
                    continue;
                }
                let Some(name) = alias_name(alias) else { continue };
                if seen.contains(&name) {
                    super::report(
                        cx,
                        alias,
                        format!("`{name}` already names another column of this select list"),
                    )
                    .emit();
                } else {
                    seen.push(name);
                }
            }
        }
    }
}
